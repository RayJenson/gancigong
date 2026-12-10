use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReviewMode {
    #[default]
    Gentle,
    Fullscreen,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum PracticeMode {
    #[default]
    Auto,
    Spell,
    Choice,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum LearnOrder {
    #[default]
    Created,
    Term,
    Random,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum LockLevel {
    #[default]
    App,
    Kiosk,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeAccent {
    #[default]
    Blue,
    Pine,
    Ocean,
    Sakura,
    Violet,
    Amber,
    Slate,
}

/// 桌面飘词的移动方向
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordRainDirection {
    /// 右往左（默认，像字幕）
    #[default]
    Rtl,
    /// 左往右
    Ltr,
}

/// 桌面飘词的颜色取法
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordRainColorMode {
    /// 跟随主题色
    #[default]
    Accent,
    /// 固定颜色（word_rain_color）
    Solid,
    /// 每个词从主题调色板里随机取一个
    Random,
}

/// 桌面飘词优先飘哪一类词
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordRainSource {
    /// 错词 + 待复习 + 今日新学 混合
    #[default]
    Mix,
    /// 错词本 / 高遗忘词
    Wrong,
    /// 已到期待复习
    Due,
    /// 今日新学
    Today,
}

/// 飘词带放在哪块屏幕上
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordRainDisplay {
    /// 固定在主屏
    #[default]
    Primary,
    /// 跟着鼠标走
    Cursor,
}


#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TimeWindow {
    pub id: String,
    pub start: String,
    pub end: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub windows: Vec<TimeWindow>,
    pub interval_minutes: i64,
    pub words_per_round: i64,
    pub daily_new_words: i64,
    pub mode: ReviewMode,
    pub practice_mode: PracticeMode,
    /// 取新词的顺序
    pub learn_order: LearnOrder,
    pub lock_level: LockLevel,
    pub lock_all_displays: bool,
    pub delay_quota_per_day: i64,
    pub delay_minutes: i64,
    pub tts_enabled: bool,
    /// Edge TTS 发音人 id，空串 = 用默认音色
    pub tts_voice: String,
    /// 发音引擎：edge / youdao / system
    pub tts_engine: crate::tts::TtsEngine,
    /// TTS 专用代理（http://127.0.0.1:7890），空串 = 直连
    pub tts_proxy: String,
    pub autostart: bool,
    pub active_list_id: Option<i64>,
    pub theme_mode: ThemeMode,
    pub theme_accent: ThemeAccent,
    /// 数据目录 theme/ 下的文件名，空串表示没有自定义背景
    pub theme_background: String,
    /// 0–100，越大背景越清楚
    pub theme_scrim: i64,
    /// 桌面悬浮球常驻开关
    pub float_ball: bool,
    /// 悬浮球上次的位置（逻辑像素），None = 使用默认位置
    pub float_x: Option<i64>,
    pub float_y: Option<i64>,
    /// 悬浮球直径（逻辑像素，不含外圈倒计时环）
    pub float_ball_size: i64,
    /// 悬浮球自定义图标文件名（数据目录 floatball/ 下），空串 = 用默认软件图标
    pub float_ball_image: String,
    /// 启动时自动向 GitHub Releases 查一次有没有新版本
    pub update_auto_check: bool,
    /// 上次成功检查更新的时间（毫秒时间戳），None = 从没查过
    pub update_checked_at: Option<i64>,
    /// 语境学习：是否调用在线翻译（把字幕整句翻成中文）
    pub context_translate_enabled: bool,
    /// 翻译用哪个模型（ai_models.id），None = 取第一个可用的
    pub translation_model_id: Option<i64>,
    /// 语境内容导入的默认目录，空串 = 「文档/赶词工导入」
    pub context_import_dir: String,

    /* ---- 桌面飘词（屏幕顶部横向滚动的单词） ---- */
    /// 总开关
    pub word_rain: bool,
    /// 优先飘哪一类词
    pub word_rain_source: WordRainSource,
    /// 两次投放的最小间隔（秒）
    pub word_rain_min_interval: i64,
    /// 两次投放的最大间隔（秒）
    pub word_rain_max_interval: i64,
    /// 每次投放几个词
    pub word_rain_per_batch: i64,
    /// 同屏最多同时存在几个词
    pub word_rain_max_live: i64,
    /// 移动速度（逻辑像素/秒）
    pub word_rain_speed: i64,
    pub word_rain_direction: WordRainDirection,
    pub word_rain_font_size: i64,
    /// 空串 = 用界面默认字体
    pub word_rain_font_family: String,
    pub word_rain_color_mode: WordRainColorMode,
    /// #RRGGBB，仅 color_mode = solid 时生效
    pub word_rain_color: String,
    /// 整体不透明度 0–100
    pub word_rain_opacity: i64,
    /// 文字描边：浅色桌面/白底文档下白字会消失，默认开
    pub word_rain_stroke: bool,
    /// 轨道条数 1–3
    pub word_rain_lanes: i64,
    /// 飘词带距屏幕顶部的距离（逻辑像素）
    pub word_rain_top_offset: i64,
    /// 悬停展开释义时是否附带音标
    pub word_rain_show_phonetic: bool,
    /// 鼠标停住多久才认定为悬停（毫秒），防止扫过时一串词乱停
    pub word_rain_hover_delay: i64,
    /// 只在设置里的复习时段内飘
    pub word_rain_only_in_window: bool,
    /// 前台是全屏应用（游戏 / 全屏视频）时不飘
    pub word_rain_hide_fullscreen: bool,
    /// 飘词带放在主屏还是跟着鼠标走
    pub word_rain_display: WordRainDisplay,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            windows: vec![TimeWindow {
                id: "w1".into(),
                start: "09:00".into(),
                end: "21:30".into(),
            }],
            interval_minutes: 20,
            words_per_round: 10,
            daily_new_words: 10,
            mode: ReviewMode::Gentle,
            practice_mode: PracticeMode::Auto,
            learn_order: LearnOrder::Created,
            lock_level: LockLevel::App,
            lock_all_displays: true,
            delay_quota_per_day: 3,
            delay_minutes: 10,
            tts_enabled: true,
            tts_voice: crate::tts::default_voice().to_string(),
            tts_engine: crate::tts::TtsEngine::Edge,
            tts_proxy: String::new(),
            autostart: false,
            active_list_id: None,
            theme_mode: ThemeMode::System,
            theme_accent: ThemeAccent::Blue,
            theme_background: String::new(),
            theme_scrim: 60,
            float_ball: true,
            float_x: None,
            float_y: None,
            float_ball_size: 46,
            float_ball_image: String::new(),
            update_auto_check: true,
            update_checked_at: None,
            context_translate_enabled: false,
            translation_model_id: None,
            context_import_dir: String::new(),
            word_rain: false,
            word_rain_source: WordRainSource::Mix,
            word_rain_min_interval: 25,
            word_rain_max_interval: 75,
            word_rain_per_batch: 2,
            word_rain_max_live: 5,
            word_rain_speed: 70,
            word_rain_direction: WordRainDirection::Rtl,
            word_rain_font_size: 18,
            word_rain_font_family: String::new(),
            word_rain_color_mode: WordRainColorMode::Accent,
            word_rain_color: "#3B82F6".into(),
            word_rain_opacity: 85,
            word_rain_stroke: true,
            word_rain_lanes: 2,
            word_rain_top_offset: 24,
            word_rain_show_phonetic: false,
            word_rain_hover_delay: 150,
            word_rain_only_in_window: false,
            word_rain_hide_fullscreen: true,
            word_rain_display: WordRainDisplay::Primary,
        }
    }
}

fn num(v: &Value, key: &str, min: i64, max: i64, def: i64) -> i64 {
    match v.get(key).and_then(|x| x.as_f64()) {
        Some(f) if f.is_finite() => (f.round() as i64).clamp(min, max),
        _ => def,
    }
}

fn text<'a>(v: &'a Value, key: &str, def: &'a str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or(def)
}

fn flag(v: &Value, key: &str, def: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(def)
}

impl Settings {
    /// 与旧版 sanitize 同规则：非法/越界值回退默认
    pub fn from_value(v: &Value) -> Self {
        let d = Settings::default();
        let mut windows = Vec::new();
        if let Some(arr) = v.get("windows").and_then(|x| x.as_array()) {
            for (i, w) in arr.iter().enumerate() {
                let (Some(start), Some(end)) = (
                    w.get("start").and_then(|x| x.as_str()),
                    w.get("end").and_then(|x| x.as_str()),
                ) else {
                    continue;
                };
                if start.is_empty() || start == end {
                    continue;
                }
                let id = w
                    .get("id")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| format!("w{}", i + 1));
                windows.push(TimeWindow {
                    id,
                    start: start.to_string(),
                    end: end.to_string(),
                });
            }
        }
        if windows.is_empty() {
            windows = d.windows.clone();
        }
        let active_list = v
            .get("activeListId")
            .and_then(|x| x.as_f64())
            .filter(|f| f.is_finite() && f.fract() == 0.0)
            .map(|f| f as i64);
        let mut s = Self {
            windows,
            interval_minutes: num(v, "intervalMinutes", 1, 240, d.interval_minutes),
            words_per_round: num(v, "wordsPerRound", 1, 60, d.words_per_round),
            daily_new_words: num(v, "dailyNewWords", 1, 100, d.daily_new_words),
            mode: match text(v, "mode", "gentle") {
                "fullscreen" => ReviewMode::Fullscreen,
                "gentle" => ReviewMode::Gentle,
                _ => d.mode,
            },
            practice_mode: match text(v, "practiceMode", "auto") {
                "spell" => PracticeMode::Spell,
                "choice" => PracticeMode::Choice,
                "auto" => PracticeMode::Auto,
                _ => d.practice_mode,
            },
            learn_order: match text(v, "learnOrder", "created") {
                "term" => LearnOrder::Term,
                "random" => LearnOrder::Random,
                "created" => LearnOrder::Created,
                _ => d.learn_order,
            },
            lock_level: match text(v, "lockLevel", "app") {
                "kiosk" => LockLevel::Kiosk,
                "app" => LockLevel::App,
                _ => d.lock_level,
            },
            lock_all_displays: flag(v, "lockAllDisplays", d.lock_all_displays),
            delay_quota_per_day: num(v, "delayQuotaPerDay", 0, 20, d.delay_quota_per_day),
            delay_minutes: num(v, "delayMinutes", 1, 120, d.delay_minutes),
            tts_enabled: flag(v, "ttsEnabled", d.tts_enabled),
            tts_voice: {
                let id = text(v, "ttsVoice", "");
                if crate::tts::is_known_voice(id) {
                    id.to_string()
                } else {
                    d.tts_voice.clone()
                }
            },
            tts_engine: match text(v, "ttsEngine", "edge") {
                "youdao" => crate::tts::TtsEngine::Youdao,
                "system" => crate::tts::TtsEngine::System,
                "edge" => crate::tts::TtsEngine::Edge,
                _ => d.tts_engine,
            },
            tts_proxy: safe_proxy(text(v, "ttsProxy", "")),
            autostart: flag(v, "autostart", d.autostart),
            active_list_id: active_list,
            theme_mode: match text(v, "themeMode", "system") {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                "system" => ThemeMode::System,
                _ => d.theme_mode,
            },
            theme_accent: match text(v, "themeAccent", "blue") {
                "blue" => ThemeAccent::Blue,
                "ocean" => ThemeAccent::Ocean,
                "sakura" => ThemeAccent::Sakura,
                "violet" => ThemeAccent::Violet,
                "amber" => ThemeAccent::Amber,
                "slate" => ThemeAccent::Slate,
                "pine" => ThemeAccent::Pine,
                _ => d.theme_accent,
            },
            theme_background: safe_file_name(text(v, "themeBackground", "")),
            theme_scrim: num(v, "themeScrim", 0, 100, d.theme_scrim),
            float_ball: flag(v, "floatBall", d.float_ball),
            float_x: opt_coord(v, "floatX"),
            float_y: opt_coord(v, "floatY"),
            // 球小到 32 以下就只剩一个点，大到 120 已经比快捷菜单还宽，两头都没意义
            float_ball_size: num(v, "floatBallSize", 32, 120, d.float_ball_size),
            float_ball_image: safe_file_name(text(v, "floatBallImage", "")),
            update_auto_check: flag(v, "updateAutoCheck", d.update_auto_check),
            update_checked_at: opt_ts(v, "updateCheckedAt"),
            context_translate_enabled: flag(v, "contextTranslateEnabled", d.context_translate_enabled),
            translation_model_id: v.get("translationModelId").and_then(|x| x.as_i64()),
            context_import_dir: text(v, "contextImportDir", "").trim().to_string(),
            word_rain: flag(v, "wordRain", d.word_rain),
            word_rain_source: match text(v, "wordRainSource", "mix") {
                "wrong" => WordRainSource::Wrong,
                "due" => WordRainSource::Due,
                "today" => WordRainSource::Today,
                "mix" => WordRainSource::Mix,
                _ => d.word_rain_source,
            },
            word_rain_min_interval: num(v, "wordRainMinInterval", 5, 300, d.word_rain_min_interval),
            word_rain_max_interval: num(v, "wordRainMaxInterval", 5, 300, d.word_rain_max_interval),
            word_rain_per_batch: num(v, "wordRainPerBatch", 1, 5, d.word_rain_per_batch),
            word_rain_max_live: num(v, "wordRainMaxLive", 1, 8, d.word_rain_max_live),
            word_rain_speed: num(v, "wordRainSpeed", 20, 200, d.word_rain_speed),
            word_rain_direction: match text(v, "wordRainDirection", "rtl") {
                "ltr" => WordRainDirection::Ltr,
                "rtl" => WordRainDirection::Rtl,
                _ => d.word_rain_direction,
            },
            word_rain_font_size: num(v, "wordRainFontSize", 12, 40, d.word_rain_font_size),
            word_rain_font_family: text(v, "wordRainFontFamily", "").trim().to_string(),
            word_rain_color_mode: match text(v, "wordRainColorMode", "accent") {
                "solid" => WordRainColorMode::Solid,
                "random" => WordRainColorMode::Random,
                "accent" => WordRainColorMode::Accent,
                _ => d.word_rain_color_mode,
            },
            word_rain_color: safe_hex_color(text(v, "wordRainColor", "")),
            word_rain_opacity: num(v, "wordRainOpacity", 20, 100, d.word_rain_opacity),
            word_rain_stroke: flag(v, "wordRainStroke", d.word_rain_stroke),
            word_rain_lanes: num(v, "wordRainLanes", 1, 3, d.word_rain_lanes),
            word_rain_top_offset: num(v, "wordRainTopOffset", 0, 400, d.word_rain_top_offset),
            word_rain_show_phonetic: flag(v, "wordRainShowPhonetic", d.word_rain_show_phonetic),
            word_rain_hover_delay: num(v, "wordRainHoverDelay", 0, 2000, d.word_rain_hover_delay),
            word_rain_only_in_window: flag(v, "wordRainOnlyInWindow", d.word_rain_only_in_window),
            word_rain_hide_fullscreen: flag(v, "wordRainHideFullscreen", d.word_rain_hide_fullscreen),
            word_rain_display: match text(v, "wordRainDisplay", "primary") {
                "cursor" => WordRainDisplay::Cursor,
                "primary" => WordRainDisplay::Primary,
                _ => d.word_rain_display,
            },
        };
        // 间隔上下限录反了也要能用：把上限抬到下限，别让生成器算出负延时
        if s.word_rain_max_interval < s.word_rain_min_interval {
            s.word_rain_max_interval = s.word_rain_min_interval;
        }
        s
    }
}

/// 悬浮球坐标：只接受有限数值，钳到 i32 范围内防止异常值
fn opt_coord(v: &Value, key: &str) -> Option<i64> {
    v.get(key)
        .and_then(|x| x.as_f64())
        .filter(|f| f.is_finite())
        .map(|f| (f.round() as i64).clamp(-100_000, 100_000))
}

/// 毫秒时间戳：只接受合理的正数，异常值当作「没查过」
fn opt_ts(v: &Value, key: &str) -> Option<i64> {
    v.get(key)
        .and_then(|x| x.as_f64())
        .filter(|f| f.is_finite())
        .map(|f| f.round() as i64)
        .filter(|n| *n > 0)
}

/// 只接受纯文件名，防止渲染层传入路径穿越
fn safe_file_name(name: &str) -> String {
    let ok = !name.is_empty()
        && name.len() <= 120
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && !name.contains("..");
    if ok {
        name.to_string()
    } else {
        String::new()
    }
}

/// 代理地址：只留可见 ASCII、去掉空白，防止把奇怪的东西塞进请求头
fn safe_proxy(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_graphic())
        .take(200)
        .collect()
}

/// 飘词颜色只接受 #RGB / #RRGGBB，别的一律回退到默认蓝，
/// 免得渲染层把 `url(...)` 之类的字符串塞进 style
fn safe_hex_color(raw: &str) -> String {
    let t = raw.trim();
    let ok = matches!(t.len(), 4 | 7)
        && t.starts_with('#')
        && t[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        t.to_string()
    } else {
        "#3B82F6".to_string()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WordInput {
    pub term: Option<String>,
    pub phonetic: Option<String>,
    pub meaning: Option<String>,
    pub example: Option<String>,
    pub tags: Option<String>,
    /// None = 不改；Some(0) = 移出单元；Some(id) = 归入单元
    pub unit_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WordQuery {
    pub list_id: Option<i64>,
    /// 0 = 只看未分单元的单词
    pub unit_id: Option<i64>,
    pub query: Option<String>,
    pub need_meaning_only: Option<bool>,
    /// 取词范围：all / dueToday / learnedToday / learned / wrong /
    /// studiedToday（今日已学）/ wrongReview（错词本）/ reviewing（复习中）
    pub scope: Option<String>,
    pub sort: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// 桌面飘词要显示的一个词：只要够渲染的最小集合，别把整行 WordRow 塞过去
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WordRainWord {
    pub id: i64,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WordRow {
    pub id: i64,
    pub list_id: i64,
    pub unit_id: Option<i64>,
    pub unit_name: String,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub example: String,
    pub tags: String,
    pub need_meaning: i64,
    pub created_at: i64,
    pub interval_days: i64,
    pub interval_minutes: i64,
    pub due_at: Option<i64>,
    pub reps: i64,
    pub lapses: i64,
    pub last_rating: Option<i64>,
}

/// 内置词书的扩展信息：真题、例句、同近义、同根、短语等（均为 JSON 数组的原始字符串，
/// 前端按需 JSON.parse，后续加字段不用改 Rust 接口）
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WordDetail {
    pub word_id: i64,
    pub source: String,
    pub book_key: String,
    pub source_word_id: String,
    pub book_id: String,
    pub uk_phone: String,
    pub us_phone: String,
    pub examples: String,
    pub exam_sentences: String,
    pub quizzes: String,
    pub synonyms: String,
    pub antonyms: String,
    pub rel_words: String,
    pub phrases: String,
    pub memory: String,
    pub extra_json: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FormItem {
    pub form: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum CardMode {
    Spell,
    Choice,
    Reveal,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CardData {
    pub word_id: i64,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub example: String,
    pub forms: Vec<FormItem>,
    pub mode: CardMode,
    pub options: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LearnRound {
    pub cards: Vec<CardData>,
    pub wrong_today: Vec<WrongWord>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LearnEntry {
    pub word_id: i64,
    pub rating: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LearnFinish {
    pub rated: i64,
    pub known: i64,
    pub wrong_today: Vec<WrongWord>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WrongWord {
    pub word_id: i64,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
}

/// 永久错词本条目：一旦答错就留在这里，只有手动移出才会删除
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WrongBookEntry {
    pub word_id: i64,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub last_wrong_at: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WrongBookCounts {
    pub today: i64,
    pub total: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RoundPlan {
    pub round_id: i64,
    pub mode: ReviewMode,
    pub lock_level: LockLevel,
    pub tts_enabled: bool,
    pub delay_quota_left: i64,
    pub cards: Vec<CardData>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ListInfo {
    pub id: i64,
    pub name: String,
    pub remark: String,
    pub word_count: i64,
    pub due_count: i64,
    pub unit_count: i64,
    /// 这本词书专属的背词顺序；None = 跟随全局设置
    pub learn_order: Option<LearnOrder>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UnitInfo {
    pub id: i64,
    pub list_id: i64,
    pub name: String,
    pub position: i64,
    pub word_count: i64,
    pub due_count: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpsertResult {
    pub row: WordRow,
    pub from_dictionary: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WordCounts {
    pub total: i64,
    pub mastered: i64,
    pub fresh: i64,
    pub need_meaning: i64,
    pub due_now: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QuotaState {
    pub used: i64,
    pub quota: i64,
    pub left: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DayStat {
    pub day: String,
    pub words: i64,
    pub known: i64,
    pub rate: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RoundSummary {
    pub id: i64,
    pub planned_at: i64,
    pub mode: String,
    pub planned: i64,
    pub rated: i64,
    pub status: String,
    pub know_rate: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DashboardState {
    pub next_fire_at: Option<i64>,
    /// next_fire_at 被设定的时刻，null 表示当前没有排程
    pub schedule_set_at: Option<i64>,
    pub next_fire_reason: String,
    pub active_list_id: Option<i64>,
    pub active_list_name: String,
    pub due_today: i64,
    pub due_tomorrow: i64,
    pub due_after_tomorrow: i64,
    pub review_due: i64,
    pub mastered: i64,
    pub fresh: i64,
    pub daily_new_words: i64,
    pub new_today: i64,
    pub need_meaning: i64,
    pub total_words: i64,
    pub delay_used: i64,
    pub delay_quota: i64,
    pub delay_minutes: i64,
    pub mode: ReviewMode,
    pub lock_level: LockLevel,
    pub rounds_today: i64,
    pub words_today: i64,
    pub recent_rounds: Vec<RoundSummary>,
    pub windows: Vec<TimeWindow>,
    pub interval_minutes: i64,
    pub scheduler_active: bool,
    /// 今日错词（错词本里今天新增的）
    pub wrong_today: i64,
    /// 错词本里的全部错词
    pub wrong_total: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryStatus {
    pub loaded: bool,
    pub count: i64,
    pub source: String,
    pub generated_at: String,
    pub bytes: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingsBundle {
    pub settings: Settings,
    pub dictionary: DictionaryStatus,
    pub data_dir: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// 当前运行的版本，来自 CARGO_PKG_VERSION
    pub current_version: String,
    /// GitHub 上最新的 tag，None = 仓库还没有发布过 Release
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_url: Option<String>,
    pub release_name: Option<String>,
    /// Release 正文（Markdown 原文）
    pub notes: String,
    pub published_at: Option<String>,
    /// 本次检查的时刻（毫秒）
    pub checked_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FloatBallState {
    /// 球体直径（逻辑像素）
    pub size: i64,
    /// 自定义图标的 data URL；None = 用默认软件图标
    pub image_url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ThemeState {
    pub mode: ThemeMode,
    pub accent: ThemeAccent,
    pub background_url: Option<String>,
    pub scrim: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TopLapse {
    pub term: String,
    pub meaning: String,
    pub lapses: i64,
    pub reps: i64,
    pub interval_days: i64,
    pub interval_minutes: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatsOverview {
    pub counts: WordCounts,
    pub daily: Vec<DayStat>,
    pub top_lapses: Vec<TopLapse>,
    pub streak: i64,
    pub words_today: i64,
    pub know_rate_today: Option<i64>,
    pub delay: QuotaState,
    pub rounds_done: i64,
    pub next_fire_at: Option<i64>,
    pub settings: StatsSettings,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatsSettings {
    pub mode: ReviewMode,
    pub lock_level: LockLevel,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FlowStatus {
    pub next_fire_at: Option<i64>,
    /// next_fire_at 被设定的时刻，null 表示当前没有排程
    pub schedule_set_at: Option<i64>,
    pub reason: String,
    pub scheduler_active: bool,
    pub session_round_id: Option<i64>,
    pub kiosk_engaged: bool,
    pub escape_shortcut_ready: bool,
    pub escape_shortcut_combo: String,
    pub delay: QuotaState,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StartResult {
    pub ok: bool,
    pub reason: Option<String>,
    pub round_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RateResult {
    pub next_due_at: i64,
    pub interval_days: i64,
    pub interval_minutes: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DelayResult {
    pub ok: bool,
    pub left: i64,
    pub minutes: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct KioskStatus {
    pub engaged: bool,
    pub pid: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LookupHit {
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub tags: Vec<String>,
    pub forms: Vec<FormItem>,
    pub matched_via: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DictHit {
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub matched_via: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CsvPick {
    pub path: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub count: i64,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub created: i64,
    pub updated: i64,
    pub skipped: i64,
    pub filled_from_dict: i64,
    pub missing_meaning: i64,
    pub total_rows: i64,
    pub errors: Vec<String>,
    pub file_name: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DelayDeniedPayload {
    pub round_id: i64,
    pub used: i64,
    pub quota: i64,
}
