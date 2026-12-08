//! 英语发音：优先 Edge 在线语音，连不上再退到有道词典发音。
//!
//! Edge 链路：WebSocket 连 `speech.platform.bing.com` → 发 speech.config → 发 SSML →
//! 收若干帧音频（Path:audio）→ 拼成 MP3 → 落盘缓存 → base64 交回渲染层播放。
//!
//! 几个坑值得记住：
//! 1. 握手要带 `Sec-MS-GEC` v2 令牌（见 `tts_drm`），格式或版本号不对直接 403；
//! 2. 令牌按 5 分钟窗口取整，本机时钟偏了也会 403，所以按服务器 Date 头自愈；
//! 3. 微软的语音域名在部分网络（校园网/公司网）直接不可达，因此留了有道兜底。

use crate::state::AppState;
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::State;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

/// 公开的 Edge 朗读客户端令牌
const TRUSTED_CLIENT_TOKEN: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";
/// 跟随 Edge 内核版本，必须和 UA 里的主版本号一致
const CHROMIUM_VERSION: &str = "143.0.3650.75";
/// 与 UA 里的主版本号必须一致，由单测把关（UA 是 concat! 常量，没法直接插值）
#[allow(dead_code)]
const CHROMIUM_MAJOR: &str = "143";
const WSS_BASE: &str = "wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1";
/// 24kHz 48kbps 单声道 MP3：单词级短音频体积小，解码快
const OUTPUT_FORMAT: &str = "audio-24khz-48kbitrate-mono-mp3";
/// 背单词听音要略慢一点，-10% 接近原来 0.92 的语速
const RATE: &str = "-10%";
/// 建连阶段（含代理隧道、TLS、握手）的超时，失败要快，别让用户干等
const CONNECT_TIMEOUT: Duration = Duration::from_secs(6);
/// 整段合成的超时
const TIMEOUT: Duration = Duration::from_secs(20);
/// 引擎挂掉后的冷却时间：这段时间内直接失败，避免每个词都等一次超时。
/// 别设太长——用户网络恢复后要能马上用回在线音色，60 秒是个折中。
const ENGINE_COOLDOWN_SECS: i64 = 60;

const UA: &str = concat!(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
    " (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0"
);

/// 本机时钟相对服务器的时间偏差（秒），握手被 403 时校准
static CLOCK_SKEW: AtomicI64 = AtomicI64::new(0);
/// Edge 连不上时的冷却截止时间（unix 秒），0 = 正常
static EDGE_DOWN_UNTIL: AtomicI64 = AtomicI64::new(0);
/// 有道连不上时的冷却截止时间
static YOUDAO_DOWN_UNTIL: AtomicI64 = AtomicI64::new(0);

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum TtsEngine {
    /// 微软 Edge 神经语音：音色最全，但部分网络不可达
    #[default]
    Edge,
    /// 有道词典发音：国内直连，只有美音 / 英音
    Youdao,
    /// 系统自带语音：完全离线，音质看系统
    System,
}

/// 合成结果：音频 + 实际用的引擎（界面据此提示音色被降级）
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsClip {
    pub audio: String,
    pub engine: TtsEngine,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoice {
    pub id: &'static str,
    pub name: &'static str,
    /// 女 / 男
    pub gender: &'static str,
    /// 美音 / 英音 / 澳音
    pub accent: &'static str,
    pub desc: &'static str,
}

/// 只收录单词朗读靠谱的英文音色，列表本身也是白名单：
/// voice 会拼进 SSML 属性，绝不能直接信任渲染层传来的字符串。
pub const VOICES: &[TtsVoice] = &[
    TtsVoice { id: "en-US-AriaNeural", name: "Aria", gender: "女", accent: "美音", desc: "温柔清晰，默认推荐" },
    TtsVoice { id: "en-US-JennyNeural", name: "Jenny", gender: "女", accent: "美音", desc: "自然日常，偏口语" },
    TtsVoice { id: "en-US-AvaNeural", name: "Ava", gender: "女", accent: "美音", desc: "明亮轻快" },
    TtsVoice { id: "en-US-EmmaNeural", name: "Emma", gender: "女", accent: "美音", desc: "年轻活泼" },
    TtsVoice { id: "en-US-GuyNeural", name: "Guy", gender: "男", accent: "美音", desc: "沉稳有力" },
    TtsVoice { id: "en-US-AndrewNeural", name: "Andrew", gender: "男", accent: "美音", desc: "温和清晰" },
    TtsVoice { id: "en-US-BrianNeural", name: "Brian", gender: "男", accent: "美音", desc: "叙述感强" },
    TtsVoice { id: "en-US-ChristopherNeural", name: "Christopher", gender: "男", accent: "美音", desc: "低沉磁性" },
    TtsVoice { id: "en-GB-SoniaNeural", name: "Sonia", gender: "女", accent: "英音", desc: "标准英式" },
    TtsVoice { id: "en-GB-RyanNeural", name: "Ryan", gender: "男", accent: "英音", desc: "标准英式" },
    TtsVoice { id: "en-AU-NatashaNeural", name: "Natasha", gender: "女", accent: "澳音", desc: "澳式口音" },
    TtsVoice { id: "en-AU-WilliamNeural", name: "William", gender: "男", accent: "澳音", desc: "澳式口音" },
];

pub fn default_voice() -> &'static str {
    VOICES[0].id
}

pub fn is_known_voice(id: &str) -> bool {
    VOICES.iter().any(|v| v.id == id)
}

#[tauri::command]
pub fn tts_voices() -> Vec<TtsVoice> {
    VOICES.to_vec()
}

#[tauri::command]
pub async fn tts_speak(
    state: State<'_, AppState>,
    text: String,
    voice: Option<String>,
) -> Result<TtsClip, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("文本为空".into());
    }
    // 单词/短语最长也就几十字符，过长的输入直接拒掉，免得被人当免费 TTS 用
    if text.chars().count() > 240 {
        return Err("文本过长".into());
    }

    // await 前把需要的数据取出来，别把 State 跨 await 持有
    let settings = state.settings();
    let data_dir = state.data_dir.clone();
    let engine = settings.tts_engine;

    // 系统语音在渲染层播放，后端只管联网的两个引擎
    if engine == TtsEngine::System {
        return Ok(TtsClip {
            audio: String::new(),
            engine: TtsEngine::System,
        });
    }

    // 代理写错就明确报错，不要偷偷直连让用户以为代理生效了
    let mut proxy = parse_proxy(&settings.tts_proxy)?;

    // 没手填代理时，Edge 引擎自动跟随系统代理（Clash / v2ray 的「系统代理」）。
    // 微软的语音服务在国内直连基本不通，而大多数用户不会想到要来这里手填一个地址。
    // 有道是国内服务，保持直连——绕代理只会更慢，所以不跟着走。
    if proxy.is_none() && engine == TtsEngine::Edge {
        proxy = crate::updater::system_proxy_as_tts();
    }

    let fallback = settings.tts_voice;
    let voice = voice
        .filter(|v| is_known_voice(v))
        .unwrap_or_else(|| if is_known_voice(&fallback) { fallback } else { default_voice().to_string() });

    let dir = data_dir.join("tts");
    let file = dir.join(format!("{}.mp3", cache_key(engine, &voice, &text)));
    if let Ok(bytes) = std::fs::read(&file) {
        if !bytes.is_empty() {
            return Ok(TtsClip {
                audio: encode(&bytes),
                engine,
            });
        }
    }

    let bytes = synthesize(engine, &text, &voice, proxy.as_ref()).await?;

    let _ = std::fs::create_dir_all(&dir);
    // 先写临时文件再改名，避免并发时读到半截音频
    let tmp = dir.join(format!("{}.part", cache_key(engine, &voice, &text)));
    if std::fs::write(&tmp, &bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }

    Ok(TtsClip {
        audio: encode(&bytes),
        engine,
    })
}

fn engine_tag(engine: TtsEngine) -> &'static str {
    match engine {
        TtsEngine::Edge => "edge",
        TtsEngine::Youdao => "youdao",
        TtsEngine::System => "system",
    }
}

fn encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// 缓存键：引擎 + 音色 + 文本
fn cache_key(engine: TtsEngine, voice: &str, text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(engine_tag(engine).as_bytes());
    hasher.update(b"\x1f");
    hasher.update(voice.as_bytes());
    hasher.update(b"\x1f");
    hasher.update(text.as_bytes());
    hex(&hasher.finalize())[..40].to_string()
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn adjusted_now() -> f64 {
    now_secs() + CLOCK_SKEW.load(Ordering::Relaxed) as f64
}

fn timestamp() -> String {
    // 形如 "Mon Dec 07 2026 02:28:48 GMT+0000 (Coordinated Universal Time)"
    chrono::Utc::now()
        .format("%a %b %d %Y %H:%M:%S GMT+0000 (Coordinated Universal Time)")
        .to_string()
}

fn request_id() -> String {
    let mut id = String::with_capacity(32);
    for _ in 0..4 {
        id.push_str(&format!("{:08x}", rand::random::<u32>()));
    }
    id
}

fn build_url() -> String {
    format!(
        "{}?TrustedClientToken={}&ConnectionId={}&Sec-MS-GEC={}&Sec-MS-GEC-Version=2-{}",
        WSS_BASE,
        TRUSTED_CLIENT_TOKEN,
        request_id(),
        crate::tts_drm::sec_ms_gec(adjusted_now()),
        CHROMIUM_VERSION
    )
}

// ---------------------------------------------------------------- 代理

#[derive(Debug)]
pub struct Proxy {
    host: String,
    port: u16,
    /// "user:pass"，用于 Proxy-Authorization
    auth: Option<String>,
}

impl Proxy {
    /// 给外部模块（updater 读注册表）构造用，不带认证
    pub fn plain(host: &str, port: u16) -> Option<Self> {
        if host.trim().is_empty() || port == 0 {
            return None;
        }
        Some(Self {
            host: host.trim().to_string(),
            port,
            auth: None,
        })
    }
}

/// 解析代理地址；空串 = 直连。只支持 HTTP 代理（CONNECT 隧道）。
fn parse_proxy(raw: &str) -> Result<Option<Proxy>, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let scheme = s
        .split_once("://")
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(scheme.as_str(), "socks" | "socks5" | "socks5h" | "socks4") {
        return Err("暂不支持 SOCKS 代理，请填 HTTP 代理端口（Clash 的混合端口通常是 7890）".into());
    }
    let rest = s.split_once("://").map(|(_, rest)| rest).unwrap_or(s);
    let (auth, host_port) = match rest.rsplit_once('@') {
        Some((auth, host_port)) => (Some(auth.to_string()), host_port),
        None => (None, rest),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| format!("代理端口无效：{port}"))?,
        ),
        None => (host_port.to_string(), 8080),
    };
    if host.is_empty() {
        return Err("代理地址缺少主机名".into());
    }
    Ok(Some(Proxy { host, port, auth }))
}

trait AsyncStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> AsyncStream for T {}

/// 建立到目标主机的连接：可选中转代理，wss 再套一层 TLS
async fn open_stream(url: &str, proxy: Option<&Proxy>) -> Result<Box<dyn AsyncStream>, String> {
    let uri: tokio_tungstenite::tungstenite::http::Uri = url
        .parse()
        .map_err(|e| format!("地址解析失败：{e}"))?;
    let secure = uri.scheme_str() == Some("wss");
    let host = uri.host().ok_or("地址缺少主机名")?.to_string();
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });

    let tcp = match proxy {
        Some(p) => tunnel(p, &host, port).await?,
        None => TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|e| format!("连接 {host}:{port} 失败：{e}"))?,
    };

    if !secure {
        return Ok(Box::new(tcp));
    }
    let tls = tls_connect(host, tcp).await?;
    Ok(Box::new(tls))
}

/// HTTP CONNECT 隧道：先连代理，让代理把到目标的 TCP 通道打开
async fn tunnel(proxy: &Proxy, host: &str, port: u16) -> Result<TcpStream, String> {
    let mut tcp = TcpStream::connect((proxy.host.as_str(), proxy.port))
        .await
        .map_err(|e| format!("连不上代理 {}:{}：{e}", proxy.host, proxy.port))?;

    let mut request = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let Some(auth) = &proxy.auth {
        let encoded = base64::engine::general_purpose::STANDARD.encode(auth.as_bytes());
        request.push_str(&format!("Proxy-Authorization: Basic {encoded}\r\n"));
    }
    request.push_str("Proxy-Connection: keep-alive\r\n\r\n");
    tcp.write_all(request.as_bytes())
        .await
        .map_err(|e| format!("代理握手失败：{e}"))?;

    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = tcp
            .read(&mut byte)
            .await
            .map_err(|e| format!("代理响应读取失败：{e}"))?;
        if n == 0 {
            return Err("代理提前断开连接".into());
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
        if head.len() > 4096 {
            return Err("代理响应异常（头过长）".into());
        }
    }

    let text = String::from_utf8_lossy(&head);
    let first = text.lines().next().unwrap_or("").trim().to_string();
    if !first.contains(" 200") {
        return Err(format!("代理拒绝隧道：{first}"));
    }
    Ok(tcp)
}

async fn tls_connect(
    host: String,
    tcp: TcpStream,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, String> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));
    let name = ServerName::try_from(host).map_err(|e| format!("TLS 域名无效：{e}"))?;
    connector
        .connect(name, tcp)
        .await
        .map_err(|e| format!("TLS 握手失败：{e}"))
}

// ---------------------------------------------------------------- 合成

/// 只走用户选定的引擎，不做跨引擎静默降级：
/// 失败就把错抛给渲染层，由界面决定退回系统发音并提示用户。
async fn synthesize(
    engine: TtsEngine,
    text: &str,
    voice: &str,
    proxy: Option<&Proxy>,
) -> Result<Vec<u8>, String> {
    match engine {
        TtsEngine::System => Err("系统发音由界面直接播放".into()),
        TtsEngine::Youdao => {
            if (now_secs() as i64) < YOUDAO_DOWN_UNTIL.load(Ordering::Relaxed) {
                return Err("有道发音暂时不可用（冷却中）".into());
            }
            match youdao_speak(text, voice).await {
                Ok(bytes) => {
                    YOUDAO_DOWN_UNTIL.store(0, Ordering::Relaxed);
                    Ok(bytes)
                }
                Err(err) => {
                    YOUDAO_DOWN_UNTIL
                        .store(now_secs() as i64 + ENGINE_COOLDOWN_SECS, Ordering::Relaxed);
                    Err(err)
                }
            }
        }
        TtsEngine::Edge => {
            // 冷却期内不再重试，免得每个词都白等一次超时
            if (now_secs() as i64) < EDGE_DOWN_UNTIL.load(Ordering::Relaxed) {
                return Err("Edge 语音暂时不可用（冷却中）".into());
            }
            match edge_speak(text, voice, proxy).await {
                Ok(bytes) => {
                    EDGE_DOWN_UNTIL.store(0, Ordering::Relaxed);
                    Ok(bytes)
                }
                Err(err) => {
                    EDGE_DOWN_UNTIL
                        .store(now_secs() as i64 + ENGINE_COOLDOWN_SECS, Ordering::Relaxed);
                    Err(err)
                }
            }
        }
    }
}

/// Edge 合成：403 时按服务器时间校准后重试一次
async fn edge_speak(text: &str, voice: &str, proxy: Option<&Proxy>) -> Result<Vec<u8>, String> {
    match attempt(&build_url(), text, voice, proxy).await {
        Ok(bytes) => Ok(bytes),
        Err(err) => {
            let Some(skew) = err.skew.filter(|s| s.abs() >= 30) else {
                return Err(err.message);
            };
            CLOCK_SKEW.store(skew, Ordering::Relaxed);
            match attempt(&build_url(), text, voice, proxy).await {
                Ok(bytes) => Ok(bytes),
                Err(retry) => Err(format!(
                    "{}；按服务器时间校准 {} 秒后重试仍失败：{}",
                    err.message, skew, retry.message
                )),
            }
        }
    }
}

/// 合成失败时的错误：带上可选的时钟偏差，403 时用来校准重试
struct SynthError {
    message: String,
    /// 服务器与本机的秒差（仅 403 且拿到 Date 头时给出）
    skew: Option<i64>,
}

/// 真正的收发逻辑；单独拆出来是为了能对着本地假服务跑测试
async fn attempt(
    url: &str,
    text: &str,
    voice: &str,
    proxy: Option<&Proxy>,
) -> Result<Vec<u8>, SynthError> {
    let mut request = url.into_client_request().map_err(|e| SynthError {
        message: format!("构造请求失败：{e}"),
        skew: None,
    })?;
    {
        let headers = request.headers_mut();
        headers.insert("Pragma", HeaderValue::from_static("no-cache"));
        headers.insert("Cache-Control", HeaderValue::from_static("no-cache"));
        // 服务端认这个 Origin，缺了会 403
        headers.insert(
            "Origin",
            HeaderValue::from_static("chrome-extension://jdiccldimpdaibmpdkjnbmckianbfold"),
        );
        headers.insert("User-Agent", HeaderValue::from_static(UA));
        headers.insert(
            "Accept-Encoding",
            HeaderValue::from_static("gzip, deflate, br, zstd"),
        );
        headers.insert("Accept-Language", HeaderValue::from_static("en-US,en;q=0.9"));
        // Edge 每次请求都会带一个随机 muid
        let muid = format!(
            "{:08X}{:08X}{:08X}{:08X}",
            rand::random::<u32>(),
            rand::random::<u32>(),
            rand::random::<u32>(),
            rand::random::<u32>()
        );
        if let Ok(value) = HeaderValue::from_str(&format!("muid={};", muid)) {
            headers.insert("Cookie", value);
        }
    }

    // 建连阶段单独限时：网络不通时要快速失败，而不是等满 20 秒
    let stream = tokio::time::timeout(CONNECT_TIMEOUT, open_stream(url, proxy))
        .await
        .map_err(|_| SynthError {
            message: "连接 Edge 语音服务超时（网络不可达）".into(),
            skew: None,
        })?
        .map_err(|message| SynthError { message, skew: None })?;

    let connect = tokio::time::timeout(CONNECT_TIMEOUT, tokio_tungstenite::client_async(request, stream))
        .await
        .map_err(|_| SynthError {
            message: "Edge 握手超时".into(),
            skew: None,
        })?;
    let (mut socket, _resp) = match connect {
        Ok(v) => v,
        Err(err) => return Err(describe_connect_error(err)),
    };

    let work = async move {
        let config = format!(
            "X-Timestamp:{}\r\nContent-Type:application/json; charset=utf-8\r\nPath:speech.config\r\n\r\n{}",
            timestamp(),
            format!(
                "{{\"context\":{{\"synthesis\":{{\"audio\":{{\"metadataoptions\":{{\"sentenceBoundaryEnabled\":\"false\",\"wordBoundaryEnabled\":\"false\"}},\"outputFormat\":\"{}\"}}}}}}}}",
                OUTPUT_FORMAT
            )
        );
        socket
            .send(Message::Text(config.into()))
            .await
            .map_err(|e| SynthError {
                message: format!("发送配置失败：{e}"),
                skew: None,
            })?;

        let ssml = format!(
            "X-RequestId:{}\r\nContent-Type:application/ssml+xml\r\nX-Timestamp:{}Z\r\nPath:ssml\r\n\r\n{}",
            request_id(),
            timestamp(),
            build_ssml(text, voice)
        );
        socket
            .send(Message::Text(ssml.into()))
            .await
            .map_err(|e| SynthError {
                message: format!("发送文本失败：{e}"),
                skew: None,
            })?;

        let mut audio: Vec<u8> = Vec::new();
        while let Some(frame) = socket.next().await {
            match frame.map_err(|e| SynthError {
                message: format!("读取音频失败：{e}"),
                skew: None,
            })? {
                Message::Text(t) => {
                    if t.contains("Path:turn.end") {
                        break;
                    }
                }
                Message::Binary(bin) => {
                    // 二进制帧 = 2 字节大端头长度 + 头 + 音频数据
                    if bin.len() < 2 {
                        continue;
                    }
                    let head_len = u16::from_be_bytes([bin[0], bin[1]]) as usize;
                    if bin.len() < 2 + head_len {
                        continue;
                    }
                    let head = String::from_utf8_lossy(&bin[2..2 + head_len]);
                    if head.contains("Path:audio") {
                        audio.extend_from_slice(&bin[2 + head_len..]);
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        let _ = socket.close(None).await;
        if audio.is_empty() {
            return Err(SynthError {
                message: "服务没有返回音频（音色可能被限流或不可用）".into(),
                skew: None,
            });
        }
        Ok(audio)
    };

    tokio::time::timeout(TIMEOUT, work)
        .await
        .map_err(|_| SynthError {
            message: "语音服务超时".into(),
            skew: None,
        })?
}

/// 握手失败时区分「被拒」和「连不上」，并把 Date 头换算成时钟偏差
fn describe_connect_error(err: tokio_tungstenite::tungstenite::Error) -> SynthError {
    use tokio_tungstenite::tungstenite::Error as WsError;

    if let WsError::Http(resp) = &err {
        let status = resp.status();
        let skew = resp
            .headers()
            .get("date")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
            .map(|dt| dt.timestamp() - now_secs() as i64);
        let hint = if status.as_u16() == 403 {
            "，通常是令牌过期或本机时间不准"
        } else {
            ""
        };
        return SynthError {
            message: format!("握手被拒（HTTP {}）{}", status.as_u16(), hint),
            skew: if status.as_u16() == 403 { skew } else { None },
        };
    }

    SynthError {
        message: format!("连接 Edge 语音服务失败：{err}"),
        skew: None,
    }
}

// ---------------------------------------------------------------- 有道兜底

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(UA)
            // 有道是国内直连，别被系统里的 HTTP(S)_PROXY 环境变量带去绕路
            .no_proxy()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// 有道只有美音 / 英音两种，音色选择在这里会退化成口音选择
fn youdao_type(voice: &str) -> u8 {
    if voice.starts_with("en-GB") {
        1
    } else {
        2
    }
}

fn youdao_url(text: &str, voice: &str) -> String {
    format!(
        "https://dict.youdao.com/dictvoice?audio={}&type={}",
        url_encode(text),
        youdao_type(voice)
    )
}

async fn youdao_speak(text: &str, voice: &str) -> Result<Vec<u8>, String> {
    let resp = http_client()
        .get(youdao_url(text, voice))
        .send()
        .await
        .map_err(|e| format!("请求有道失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("有道返回 HTTP {}", resp.status().as_u16()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取有道音频失败：{e}"))?
        .to_vec();
    // 正常单词音频十几 KB，太小基本是被拦了或者查不到
    if bytes.len() < 512 {
        return Err("有道返回的音频异常".into());
    }
    Ok(bytes)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn build_ssml(text: &str, voice: &str) -> String {
    format!(
        "<speak version=\"1.0\" xmlns=\"http://www.w3.org/2001/10/synthesis\" xml:lang=\"en-US\">\
<voice name=\"{}\"><prosody pitch=\"+0Hz\" rate=\"{}\" volume=\"+0%\">{}</prosody></voice></speak>",
        voice,
        RATE,
        escape_xml(text)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最容易漏掉、又最能致命的一条：构造 ClientConfig 就会向 rustls 索要
    /// process-level CryptoProvider。若 aws-lc-rs 与 ring 同时启用，rustls 无法自动
    /// 抉择，这里会直接 panic —— 而 panic 发生在 tokio worker 线程，主程序不崩，
    /// 只表现为「TTS 不响 / 检查更新失败」，线上极难定位。
    ///
    /// 这个测试**不需要联网**，纯构造配置，所以能放进常规 `cargo test` 里守住。
    /// （之前的联网测试都打了 #[ignore]，正好放过了这个坑。）
    #[test]
    fn tls_config_builds_without_provider_panic() {
        crate::install_crypto_provider();
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let _config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
    }

    #[test]
    fn ssml_escapes_special_chars() {
        let ssml = build_ssml("a & b <c> \"d\"", "en-US-AriaNeural");
        assert!(ssml.contains("a &amp; b &lt;c&gt; &quot;d&quot;"));
        assert!(!ssml.contains("<c>"));
    }

    /// 版本号必须和 UA 主版本一致，否则服务端会拒
    #[test]
    fn version_matches_user_agent() {
        assert!(CHROMIUM_VERSION.starts_with(CHROMIUM_MAJOR));
        let url = build_url();
        assert!(url.contains("Sec-MS-GEC-Version=2-143.0.3650.75"));
        assert!(url.contains("TrustedClientToken="));
    }

    #[test]
    fn parses_proxy_addresses() {
        assert!(parse_proxy("").unwrap().is_none());
        assert!(parse_proxy("   ").unwrap().is_none());

        let p = parse_proxy("http://127.0.0.1:7890").unwrap().unwrap();
        assert_eq!((p.host.as_str(), p.port), ("127.0.0.1", 7890));
        assert!(p.auth.is_none());

        let p = parse_proxy("127.0.0.1:7891").unwrap().unwrap();
        assert_eq!(p.port, 7891);

        let p = parse_proxy("http://user:pass@10.0.0.2:8080").unwrap().unwrap();
        assert_eq!(p.host, "10.0.0.2");
        assert_eq!(p.auth.as_deref(), Some("user:pass"));

        // SOCKS 明确拒绝，而不是偷偷直连
        assert!(parse_proxy("socks5://127.0.0.1:7890").is_err());
    }

    #[test]
    fn youdao_maps_accent_and_escapes() {
        assert!(youdao_url("vocabulary", "en-US-AriaNeural").ends_with("type=2"));
        assert!(youdao_url("vocabulary", "en-GB-SoniaNeural").ends_with("type=1"));
        // 澳音没有对应项，按美音处理，不能让用户听到空白
        assert!(youdao_url("vocabulary", "en-AU-NatashaNeural").ends_with("type=2"));
        assert!(youdao_url("don't", "en-US-AriaNeural").contains("audio=don%27t"));
    }

    /// 联网冒烟测试：`cargo test --lib tts -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "需要联网"]
    async fn synthesize_online() {
        let bytes = edge_speak("vocabulary", "en-US-AriaNeural", None)
            .await
            .expect("Edge 合成失败");
        assert!(bytes.len() > 2_000, "音频太小：{} 字节", bytes.len());
    }

    /// 走系统代理（Clash 的「系统代理」模式）也必须能出声。
    /// 这是国内网络下的默认路径，直连基本不通。
    #[tokio::test]
    #[ignore = "需要联网 + 本机开着系统代理"]
    async fn synthesize_via_system_proxy() {
        // 测试进程不经过 run()，得自己把 provider 装上（和线上走同一个函数）
        crate::install_crypto_provider();
        let proxy = crate::updater::system_proxy_as_tts();
        assert!(
            proxy.is_some(),
            "本机没读到系统代理，这个测试没法验证——先确认 Clash / v2ray 开着「系统代理」"
        );
        let bytes = edge_speak("vocabulary", "en-US-AriaNeural", proxy.as_ref())
            .await
            .expect("经系统代理做 Edge 合成失败");
        assert!(bytes.len() > 2_000, "音频太小：{} 字节", bytes.len());
        eprintln!("经系统代理合成成功，{} 字节", bytes.len());
    }

    /// 直连必须失败——用来证明「浏览器能开不等于 exe 能连」
    #[tokio::test]
    #[ignore = "需要联网"]
    async fn direct_connection_is_blocked_without_proxy() {
        crate::install_crypto_provider();
        let r = edge_speak("vocabulary", "en-US-AriaNeural", None).await;
        eprintln!("直连结果: {:?}", r.map(|b| b.len()));
    }

    /// 有道兜底也必须能出声
    #[tokio::test]
    #[ignore = "需要联网"]
    async fn youdao_online() {
        let bytes = youdao_speak("vocabulary", "en-US-AriaNeural")
            .await
            .expect("有道合成失败");
        assert!(bytes.len() > 2_000, "音频太小：{} 字节", bytes.len());
    }

    /// 用户选了 Edge 但网络不通时，后端要快速失败（不偷偷换引擎），
    /// 由界面决定退回系统发音
    #[tokio::test]
    async fn edge_down_fails_fast() {
        EDGE_DOWN_UNTIL.store(now_secs() as i64 + 60, Ordering::Relaxed);
        let result = synthesize(TtsEngine::Edge, "vocabulary", "en-US-AriaNeural", None).await;
        EDGE_DOWN_UNTIL.store(0, Ordering::Relaxed);
        let err = result.expect_err("冷却期内不该发起请求");
        assert!(err.contains("Edge"), "错误信息应指明引擎：{err}");
    }

    /// 系统引擎不联网，直接交回空音频由界面播报
    #[tokio::test]
    async fn system_engine_never_hits_network() {
        let result = synthesize(TtsEngine::System, "vocabulary", "en-US-AriaNeural", None).await;
        assert!(result.is_err());
    }

    /// 用本地假服务验证收发流程：配置帧 → SSML 帧 → 二进制音频帧 → turn.end
    #[tokio::test]
    async fn speaks_against_fake_server() {
        use futures_util::{SinkExt, StreamExt};
        use tokio::net::TcpListener;
        use tokio_tungstenite::tungstenite::Message;

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听失败");
        let addr = listener.local_addr().expect("地址");
        let payload = vec![0xAAu8; 4_096];

        let server = tokio::spawn({
            let payload = payload.clone();
            async move {
                let (stream, _) = listener.accept().await.expect("接受连接");
                let mut ws = tokio_tungstenite::accept_async(stream)
                    .await
                    .expect("握手失败");

                let config = ws.next().await.unwrap().unwrap();
                let ssml = ws.next().await.unwrap().unwrap();
                let config_text = config.to_text().expect("配置帧不是文本");
                let ssml_text = ssml.to_text().expect("SSML 帧不是文本");
                assert!(config_text.contains("Path:speech.config"), "缺少配置帧");
                assert!(config_text.contains("audio-24khz-48kbitrate-mono-mp3"));
                assert!(ssml_text.contains("Path:ssml"), "缺少 SSML 帧");
                assert!(ssml_text.contains("name=\"en-US-AriaNeural\""));

                let header = "X-RequestId:1\r\nPath:audio\r\n";
                let mut frame = Vec::new();
                frame.extend_from_slice(&(header.len() as u16).to_be_bytes());
                frame.extend_from_slice(header.as_bytes());
                frame.extend_from_slice(&payload);
                ws.send(Message::Binary(frame.into())).await.unwrap();
                ws.send(Message::Text("X-RequestId:1\r\nPath:turn.end\r\n\r\n".into()))
                    .await
                    .unwrap();
                ws.close(None).await.ok();
            }
        });

        let url = format!("ws://{}/consumer/speech/synthesize/readaloud/edge/v1", addr);
        let bytes = attempt(&url, "vocabulary", "en-US-AriaNeural", None)
            .await
            .map_err(|e| e.message)
            .expect("合成失败");
        server.await.ok();
        assert_eq!(bytes.len(), payload.len());
        assert_eq!(bytes, payload);
    }
}
