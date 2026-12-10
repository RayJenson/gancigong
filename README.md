<div align="center">

<img src="src-tauri/icons/icon.png" width="104" alt="赶词工图标">

# 赶词工

**别让单词等你。**

一款「主动找上门」的 Windows 单词复习工具：到点自动弹窗，延后次数有限，复习完自动消失。
桌面悬浮球实时倒数下一轮复习；内置六本词书与 18,162 条离线词典，还能把自己看的视频和字幕
变成「在真实语境里复习自己的词」。排程、记录、词库全部留在本地，核心功能断网也能用。

[![Tauri](https://img.shields.io/badge/Tauri-2.12-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-backend-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Vue](https://img.shields.io/badge/Vue-3-4FC08D?logo=vue.js&logoColor=white)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4?logo=windows&logoColor=white)](#已知边界)
[![License](https://img.shields.io/badge/license-GPL--3.0-1F7A5C)](LICENSE.txt)

</div>

---

## 这是什么

大多数背单词软件假设你会主动打开它。赶词工反过来：**你把复习时段设好，剩下的交给调度器**。

到点后，它会以温和弹窗或强制全屏的方式把一轮单词推到你面前。你可以「稍后」，但每天只有固定的几次额度；额度用完，就只剩「开始复习」。复习完最后一个词，窗口自动关闭，桌面恢复原样。

不想被弹窗打扰时，桌面边缘的悬浮球会用一圈进度环告诉你「距离下一轮还有多久」，点开即可查看待复习数量或直接开始。

除了「弹窗逼你背」，还有两条路子：一是从初中到托福的内置词书直接导入词库，带例句、真题、同近义词和记忆法；二是「语境学习」——你导入自己看的视频和字幕，软件只把你词库里的词高亮出来，在真实句子里再碰一遍。

- 不是打卡工具，不排名、不社交、没有账号
- 不是云端服务，排程与词库都在本机 SQLite 里（AI 翻译是唯一可选的联网能力，需自己配 Key 并主动开启）
- 不靠意志力，靠「到点躲不掉」

## 截图

<p align="center">
  <img src="docs/screenshots/home-redesign.png" width="880" alt="主页">
  <br>
  <sub>主页：今日新词、复习倒计时、错词本、工具入口与最近轮次一屏看完</sub>
</p>

<p align="center">
  <img src="docs/screenshots/review-choice.png" width="880" alt="看词选义复习界面">
  <br>
  <sub>强制全屏复习：看英文选释义，作答后短暂停留展示判定，再自动进入下一词</sub>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/search-cn.png" alt="全局搜索，中文也能搜"></td>
    <td width="50%"><img src="docs/screenshots/word-detail.png" alt="单词详情"></td>
  </tr>
  <tr>
    <td align="center"><sub>全局搜索：英文、中文都能查到同一个词</sub></td>
    <td align="center"><sub>单词详情：音标、词形变化、学习状态与所属词书</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/review-choice-correct.png" alt="答对"></td>
    <td width="50%"><img src="docs/screenshots/review-choice-wrong.png" alt="答错，正确答案已标出"></td>
  </tr>
  <tr>
    <td align="center"><sub>答对：正确项高亮，右下角显示当日剩余延后次数</sub></td>
    <td align="center"><sub>答错：正确答案标绿、误选项标红，并展示词形变化</sub></td>
  </tr>
</table>

## 功能总览

| 模块 | 能力 |
| --- | --- |
| 主动触发 | 多个复习时段、弹窗间隔、单次词数、每日新词目标；Rust 调度器到点直接开窗，无需点击 |
| 桌面悬浮球 | 常驻圆环，倒数下一轮复习；直径 32–96px 可调，也能换成自己裁剪的图片；点开快捷菜单查看进度、待复习数与错词数，也能直接复习/背单词 |
| 桌面飘词 | 屏幕顶部一条看不见的飘词带，不定时把正在学的词横穿过去；鼠标一停就停住并浮出释义，全程鼠标穿透、不抢焦点、不挡点击 |
| 复习形态 | 温和弹窗 / 强制全屏；强制全屏再分「应用级」与「Kiosk 级」两档锁定强度 |
| 出题方式 | 看词选义、看中文默写、缺释义时翻牌；可在设置里固定或交给自动规则 |
| 背单词 | 独立沉浸式学习流：打字记词 → 选择释义 → 自评认识程度，一批学完统一写入排程，学习中暂停提醒 |
| 伪装皮肤 | 背单词页与复习弹窗可切换 Word 文档 / VS Code / CMD 终端：Word 为 A4 固定页 + TinyMCE 可编辑正文 + 页内学习区；VS Code 为资源管理器 + 可编辑代码区 + 底部注释面板学习区；CMD 为经典命令提示符 + 构建日志 + 命令行学习区；认识 / 不认识 / 太简单 / 更多 / 发音，支持 1 / 2 / 9 / M / P |
| 间隔排程 | 艾宾浩斯分钟级阶梯：5 分 → 30 分 → 12 小时 → 1/2/4/7/15/30/60 天，7 天视为已掌握 |
| 延后配额 | 默认每天 3 次、每次 10 分钟；跨天自动重置，用完只剩「开始复习」 |
| 本地词库 | 多词表、单元分组、增删改查、搜索、例句与标签、到期时间与遗忘次数 |
| 内置词书 | 随包内置初中 / 高中 / 四级 / 六级 / 考研 / 托福六本共 30,677 词，首次启动自动导入；带英美音标、例句、真题、同近义 / 反义、同根词、短语与记忆法，不覆盖自有词表 |
| 词书视角 | 每本词书一个独立详情页：掌握进度、剩余新词、背词顺序（跟随全局 / 录入 / 字母 / 随机）、每日新词量与「还剩 N 天学完」预估 |
| 单词查询 | 顶部搜索框中英文双向检索离线词典，命中即进详情页：音标、释义、词形变化、学习状态与所属词书，可顺手加入词书 |
| 错词本 | 汇总每日答错与遗忘的词，可单独发起一轮「错词复习」 |
| CSV | 导入兼容 UTF-8 / UTF-8 BOM / GBK，导出统一 UTF-8 BOM，双击 Excel 不乱码 |
| 离线词典 | 内置 18,162 个考试词条，导入时自动补音标、释义与词形变化，零联网 |
| 练习模式 | 自由默写，不写排程、不计入复习进度 |
| 练习巩固 | 5 种练法：快速记忆、看单词选中文、看中文选单词、全拼默写、听单词选中文；按今日已学 / 错词本 / 复习中取词，每组 20 个，不影响排程 |
| 语境学习 | 导入自己的视频与字幕，只高亮词库里的词；SRT / VTT / TXT、YouTube 滚动字幕与逐词时间轴、本地或网络播放、分组追剧、字幕延迟、画面截图，点词可看释义并入错词本 |
| AI 模型配置 | 服务商（Base URL + Key）+ 模型两层管理，OpenAI 兼容接口拉取可选模型并逐个连通性测试 |
| AI 翻译与简注 | 可选的整句中文翻译与逐词语境简注，按「模型 + 原文」缓存，同一句只计费一次；换模型自动换缓存 |
| 语境包导入导出 | 一组语境内容打包成 ZIP（清单 + 字幕 + 封面 + 本地视频），导入前体检体积与磁盘剩余空间，全程进度反馈 |
| 统计 | 近 14 天认识率、最容易忘记的词、词库构成、最近轮次 |
| 外观 | 亮色 / 暗色 / 跟随系统，六种主题色，可上传自定义背景并调节遮罩强度 |
| 桌面行为 | 托盘常驻、开机自启（打包态）、单实例、关闭主窗口只隐藏、悬浮球可隐藏 |
| 更新检查 | 设置页「检查更新」直读 GitHub Releases 的最新版本号，只提示不下载不静默安装；网络受限时可单独给检查请求配 HTTP 代理 |
| 音效 | 打字音效与英语发音：优先 Edge 神经语音（12 种美音 / 英音 / 澳音），网络不可达时自动退到有道发音；可分别关闭，支持单独给语音配 HTTP 代理 |
| 逃生机制 | 全局 `Ctrl + Alt + Esc`，任何锁定状态下都能中断本轮并恢复桌面 |

## 核心循环

```
设置时段 → 调度器算出下一轮 → 到点开窗 → 逐词作答 → 应用复习阶梯 → 写日志 → 关窗
                                      ↘ 点「稍后」→ 扣当日额度 → 推迟 N 分钟
```

下一轮时间由「已到期单词 + 弹窗间隔网格」共同决定：没有到期词时顺延到下一个网格点，有到期词则提前到最近到期时刻，并且始终落在你设置的复习时段内。每轮结束后计时从结束时刻重新起算，至少等满一个完整间隔再提醒，作答耗时不会把下一轮挤到刚关窗之后。悬浮球和快捷菜单展示的倒计时就来自同一份调度状态。

抽词规则（一轮 N 个，默认 10）：

1. 已学过且 `due_at <= now` 的词，按到期时间升序优先
2. 不足时补新词，按录入顺序，并受每日新词目标约束
3. 仍不足时补最接近到期的词，允许提前复习
4. 一个词都没有时不弹空窗：定时触发会留一条 `status='empty'` 的轮次记录；手动点「开始复习」只提示没有可复习的词。

## 悬浮球与下一轮提示

- 默认停靠在主屏右侧，可拖动，松手后自动吸附回工作区（保留 10px 边距），不会跑出屏幕或压住任务栏
- 直径在设置里可调（32–96px，默认 46px）：球始终占窗口 75%，剩下的留给倒计时环，改尺寸时以球心为基准重排并重新吸附
- 想要自己的图标就「选择图片」，弹出的圆形裁剪框支持拖动平移与滚轮 / 滑杆缩放，确定后按圆取景存成 256×256 透明 PNG（`数据目录/floatball/ball.png`），随时可恢复默认软件图标
- 圆环进度 = 剩余时间 / 本轮间隔，从调度器设定下一轮的时刻开始倒计时；没有排程时隐藏圆环并显示原因
- 点击悬浮球弹出快捷菜单：今日待复习、错词本数量、下一轮倒计时与进度条，以及复习 / 背单词 / 词库 / 错词本 / 统计 / 设置入口
- 开始复习时自动收起悬浮球，防止挡住弹窗或成为绕过锁定的入口；退出复习后恢复
- 右键或菜单里的「隐藏悬浮球」可关闭，设置页可重新开启
- 倒计时环与该进度条都用主题色 `--brand`（跟着设置里的主题色走），不要写成 `--accent`——那是设计系统里琥珀色高亮的 token，画出来是土黄

## 桌面飘词

- 屏幕顶部一条**鼠标穿透**的透明带（默认距顶 24px），词从右缘外进入、匀速横穿后销毁；同屏最多 5 个，投放间隔在最小值与最大值之间随机取
- 取词默认「错词 + 待复习 + 今日新学」混合，也可只取其中一类；它只做零打扰曝光，不打分、不写排程、不算进学习进度
- 窗口鼠标穿透后收不到 DOM 事件，悬停判定靠后端每 40ms 推来的全局光标坐标：命中后该词**原地停住**、下方浮现释义（可选带音标），移开继续走；点词直接跳单词详情
- **同轨道排队出发**：每条轨道记着「下一个词最早可出发时刻」，后车必须等前车走完自身宽度 + 64px 才准走；只按「哪条轨道最久没用」挑会出事——初始各轨时刻相同，两个词会从同一像素点并排叠成一坨
- 1–3 条轨道，字号、字体、方向（左右）、速度、颜色（跟随主题 / 固定 / 随机）、不透明度、描边、悬停阈值都可调，改完即时生效
- 前台是全屏应用（游戏 / 全屏视频）时自动不飘；复习弹窗出现时自动让位、结束后回来；也能从托盘「静默飘词 1 小时」
- 飘词带可固定在主屏，也可跟着鼠标所在的显示器走

## 复习排程

每个单词维护 `interval_minutes` 与 `due_at`：

| 标记 | 间隔变化 | 说明 |
| --- | --- | --- |
| 认识 | 5 分 → 30 分 → 12 小时 → 1 → 2 → 4 → 7 → 15 → 30 → 60 天 | 每次爬到阶梯下一级，60 天封顶 |
| 不认识 | 直接回到 5 分钟 | `lapses += 1`，当天进入错词本 |

间隔达到 7 天即视为「已掌握」，不再占用每日新词节奏；数据库仍以分钟存储，向上兼容早期的按天间隔。

## 三种出题方式

| 模式 | 形式 | 何时使用 |
| --- | --- | --- |
| `choice` | 看英文，从 4 个释义里选 1 个 | 复习过的词，默认自动选用 |
| `spell` | 看中文，逐字母默写英文 | 新词，默认自动选用；也适合强记忆 |
| `reveal` | 卡片翻面，自评认识 / 不认识 | 没有释义、无法出选择题时的兜底 |

设置里的「出题方式」可选 `auto`（新词默写、复习过的选义）、`spell`、`choice` 三种，即时生效。独立的「背单词」页会依次经过打字记词、选择释义、认识程度三个阶段，最后按掌握程度一次性更新排程。

## 伪装皮肤

背单词这件事，最怕被人一眼看穿。所以背单词页（以及复习弹窗）可以整套换掉外观，看起来就是手头正在干的活：

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/skin-word.png" alt="Word 文档皮肤"></td>
    <td width="33%"><img src="docs/screenshots/skin-vscode.png" alt="VS Code 皮肤"></td>
    <td width="33%"><img src="docs/screenshots/skin-cmd.png" alt="CMD 终端皮肤"></td>
  </tr>
  <tr>
    <td align="center"><sub><b>Word 文档</b><br>季度总结里夹带几个词</sub></td>
    <td align="center"><sub><b>VS Code</b><br>代码注释里夹带单词</sub></td>
    <td align="center"><sub><b>CMD 终端</b><br>命令行里跑个脚本</sub></td>
  </tr>
</table>

| 皮肤 | 假在哪 | 学习区藏在哪 |
| --- | --- | --- |
| Word 文档 | A4 固定页、功能区、状态栏一应俱全 | 正文里的一段，正文本身用 TinyMCE 真能改 |
| VS Code | 资源管理器、标签页、行号、语法高亮 | 底部「注释」面板，代码区真能敲 |
| CMD 终端 | 经典黑底命令提示符 + `npm run build` 构建日志 | 命令输出之后的交互行，光标就在后面闪 |

- 切换在背单词页右上角，选完立刻生效，下次进来还是这套皮肤
- 三套皮肤里的快捷键一致：`1` 认识、`2` 不认识、`9` 太简单、`M` 更多笔记、`P` 发音
- 换的只是外观：判定、排程、统计、错词本全部走同一套逻辑，不存在「伪装模式下学得不算」

## 练习巩固

不想动排程、又想多刷几遍时用它。五种练法，左右切换，每轮 20 个词，练完不写数据库、不计入复习进度。

<p align="center">
  <img src="docs/screenshots/reinforce.png" width="880" alt="练习巩固">
  <br>
  <sub>选练法与取词范围 → 开始练习；顶部一行会提示当前选中哪种练法</sub>
</p>

- 练法：快速记忆（翻卡看释义）、看单词选中文、看中文选单词、全拼默写、听单词选中文
- 取词：今日已学回顾、错词回顾、复习中单词，三选一，右下角显示这组能出多少词
- 全程不碰 `due_at`，练错也不会把词塞进错词本——想算进进度就去正经复习

## 内置词书

从词库里一个词一个词手敲太慢。六本词书随包内置，首次启动（或版本升级）自动解压写入本地 SQLite，已经装过的跳过，绝不覆盖你自己的词表。

| 词书 | 词条 | 词书 | 词条 |
| --- | --- | --- | --- |
| 初中词汇 | 1,987 | 高中词汇 | 3,743 |
| 英语四级 | 4,544 | 英语六级 | 3,991 |
| 考研英语 | 5,046 | 托福词汇 | 10,366 |

数据源是 [KyleBing/english-vocabulary](https://github.com/KyleBing/english-vocabulary)（BSD-3-Clause），分册合并去重后按字母排序。除了单词本身，还带英美音标、例句、真题、测验、同义词 / 反义词、同根词、短语和记忆法，存在 `word_details` 表里，单词详情页按需展开。

词书以 `*.json.gz` 随安装包发布（合计约 13 MB），运行时解压一次；重新生成：

```bash
node scripts/build-wordbooks.mjs
```

## 语境学习

背单词最尴尬的地方是：词都认识，放进真实句子里就卡壳。这一页把「你自己的词」放回「你自己在看的视频」里——字幕逐行滚，你词库里的词自动亮起来。

**四条底线**：视频和字幕都由你提供，软件不内置、不分发、不缓存第三方视频；字幕里几千个词，只高亮你词库里有的，不做泛英语教学；网络视频只做 URL 播放，不落地；字幕解析与高亮匹配全在本地，不联网。

<p align="center">
  <img src="docs/screenshots/context-groups.png" width="880" alt="语境学习分组列表">
  <br>
  <sub>语境学习：一门课 / 一个系列算一个组，卡片上标着集数与「上次看到第几集」，右上角是导入 / 导出 / 新建组</sub>
</p>

### 组织方式

一门课、一个系列算一个「组」，组下面是若干「集」。组有封面（没设就用第一集的）、简介和「上次播到哪集」，再进来自动定位；播放页被缓存，点字幕里的词跳去详情再回来，视频接着播，不从头开始。

每集可以是本地视频、网络地址，或者干脆只有字幕——纯字幕阅读也是一路。

<p align="center">
  <img src="docs/screenshots/context-episodes.jpg" width="880" alt="组内播放页与选集列表">
  <br>
  <sub>组内页：左边播放，右边「详情 / 字幕 / 命中单词 / 标记」四个页签；下方选集可切换，卡片标记本地视频还是网络地址</sub>
</p>

### 字幕解析

支持 SRT、WebVTT 和纯文本 TXT。解析在本地完成，几件麻烦事都处理了：

- 一块字幕里塞两三句时按句末标点二次切句，时间按比例插值
- YouTube 自动字幕是滚动窗口（每块前几行是上一句），只取最后一行；10ms 的「定格」重复块直接吃掉
- `>>` 换人标记、`[Music]` 音效注释、`♪` 音符等噪音剥掉，整条只剩噪音的 cue 丢弃
- `<i>` / `<font>` / `{\an8}` 等样式标签还原成纯文本
- TED 导出的 VTT 会把时间轴 + 文本整块抄两遍，重复块合并
- 带逐词时间轴的字幕（YouTube 自动字幕）按词高亮，词开始念时才亮；普通字幕不做逐词高亮

字幕比画面快或慢，可以调「字幕延迟」（毫秒，正数 = 延后）。

### 高亮与点词

从词库取词——范围可选当前词书 / 全部词书 / 仅到期词——用哈希集合匹配字幕里的表面词形，不规则变形走词典的词形映射。每个命中词按学习状态分四级：`new` 未学、`due` 待复习、`learning` 学习中、`mastered` 已掌握，颜色深浅不同。词条优先用你自己词书里的释义，比通用词典更贴你正在背的那一条。

词下方带一条中文简注（英文在上、中文在下，只取最常用的一个义项）。点高亮词弹出卡片：标准词形、音标、释义、当前状态，一键进错词本或跳单词详情——进了错词本，下一轮复习就会优先抽它。

<p align="center">
  <img src="docs/screenshots/context-play.jpg" width="880" alt="字幕高亮与逐词中文">
  <br>
  <sub>播放页：字幕里高亮词库命中的词，逐词带中文简注；右侧「命中单词」列出整集命中的词并可逐个发音，底部是字幕延迟与命中统计</sub>
</p>

整句译文也可以随时点开，中英对照着看；不同词按 `due / learning / mastered` 深浅区分，一眼能看出哪些该复习了。播放页还能截当前画面（画面与字幕已合成）存成 PNG，也能从视频截帧当这一集的封面。

### 网络视频的边界

YouTube 用 `youtube-nocookie.com/embed/`，B 站用官方 player 嵌入；本地 m3u8 走内置取流代理，配合 `hls.js` 播放，拖动进度条可用。

**跨域是硬限制**：iframe 里的播放进度读不到，网络视频时字幕降级成手动对照，不会假装能同步。UI 上也写明「视频由第三方平台提供，软件仅嵌入播放」。

### 翻译与逐词简注（可选联网）

如果想让整集字幕有中文，可以在设置 →「模型配置」里加服务商：填 Base URL 和 Key，从 OpenAI 兼容的 `GET /models` 拉取模型，勾选后逐个测试连通性。再回设置 →「语境翻译」选中要用的模型，播放页点「整句译文」。

- 整句翻译按批发送，模型漏条自动补译，解析容忍三种常见输出形状；内容审核拦截等失败单独提示，不影响其他批次
- 逐词简注按整句意思给每个词一条最短中文释义，同一个词在不同句子里分开缓存
- 缓存键带模型身份：换模型等于换译文风格，不复用旧结果；同一句重复打开不再计费
- 默认关闭，不配 Key 就完全没有这段联网请求

### 语境包导入导出

一组语境内容可以打包成 ZIP 带走：清单 + 字幕副本 + 自定义封面 + 本地视频（视频本身是压缩流，不二次压缩）。导入前先读清单、汇总解压体积、检查目标盘剩余空间，确认后再解压写回数据库；默认落在「文档 / 赶词工导入」，可在设置里改。全过程通过事件上报进度，界面上有进度条。

> 准备语料用的 `download_ted.py`（yt-dlp + ffmpeg，下载视频与英文字幕）只在本地开发时用，不随安装包发布；候选素材和授权判断记在 [`docs/CC视频素材清单.md`](docs/CC视频素材清单.md)。功能的设计与踩坑记录在 [`docs/语境学习功能-实现文档.md`](docs/语境学习功能-实现文档.md)。

## 两种复习形态与锁定强度

| 形态 | 表现 | 关闭 / 延后 |
| --- | --- | --- |
| 温和弹窗 `gentle` | 420×300 无边框窗口，置顶但不抢焦点，可拖动，默认右上角 | 点关闭或「稍后」消耗 1 次延后额度 |
| 强制全屏 `fullscreen` + `app` | 无边框全屏、最高置顶、失焦夺回、禁止关闭；可配置覆盖所有显示器 | 仅「本轮稍后」（额度未耗尽时）可用；Alt+Tab 离开会被记为中断 |
| 强制全屏 `fullscreen` + `kiosk` | 在应用级之上启动 PowerShell 低级键盘钩子，屏蔽 Win / Alt+Tab / Alt+F4 / Ctrl+Esc | 逃生键由钩子自身识别并放行 |

### 逃生与安全设计

- 全局逃生键 `Ctrl + Alt + Esc`，在任意模式下中断本轮并写入 `escape_used` 事件；已作答的词保留排程更新，未作答的词不动。
- 如果逃生键注册失败（被别的程序占用），强制模式会**自动降级为温和弹窗**，绝不锁住一个没有出口的桌面。
- Kiosk 钩子是独立 PowerShell 子进程：主进程每 1 秒写一次心跳，超过 15 秒没有心跳，子进程自行卸载钩子退出。主进程崩溃也不会把桌面锁死。
- 子进程退出码即原因：`7` 逃生、`8` 心跳超时、`9` 达到 3 小时硬上限、其他为异常。
- `Ctrl + Alt + Del` 属于 Windows 安全序列，任何用户态程序都无法屏蔽——这是刻意保留的最后退路。
- 上次异常退出留下的未完成轮次，启动时静默补记为 `aborted`，不会重复弹窗轰炸。

## 离线词典

- 数据源：[ECDICT](https://github.com/skywind3000/ECDICT) 派生的 `cdict_query@1.0.0`（MIT），构建脚本筛选 `zk / gk / cet4 / cet6 / ky` 考试标签与高频词
- 产物：[`resources/dictionary/words.json`](resources/dictionary/words.json)，实测 **18,162 词条、3.01 MB**，其中 17,334 条带音标、15,203 条带词形变化
- 额外建立「变形 → 原形」倒排索引，`abandoned`、`studies` 这类词也能查到
- 导入或新增单词时若释义为空，自动查表补全；查不到则标记为「待补充释义」
- 打包时词典作为 Tauri 资源随安装包放到安装目录的 `resources/` 下，运行时只读本地文件，**无任何出站网络请求**

重新生成词典：

```bash
npm run dict:build
```

脚本会从 npmmirror 下载源包到 `.cache/`（需要 `curl` 和 `tar`），首次约 11 MB。仓库里已经提交了生成好的 `words.json`，一般不需要重建。

## CSV 约定

- 导入编码：UTF-8（含 / 不含 BOM）与 GBK，由 Rust 端 `encoding_rs` 识别转换
- 表头自动映射：`word|term|单词|apparent` → 单词；`meaning|释义|翻译|translation|chinese` → 释义；`phonetic|音标`；`example|例句`；`tag|标签|词表`
- 只有单词列也能导入，释义走离线词典
- 导出列：`term,phonetic,meaning,example,tags,interval_days,due_at,reps,lapses`，UTF-8 BOM
- 示例文件：[`samples/四级核心20词.csv`](samples/四级核心20词.csv)

## 键盘操作

| 场景 | 按键 |
| --- | --- |
| 看词选义 | `1`–`4` 选择；判定后 `Space` / `Enter` 立即下一题 |
| 看中文默写 | 字母键输入；`Backspace` 删除；判定后 `Space` / `Enter` 立即下一题 |
| 翻牌 | `Space` 翻面；`1` 不认识；`2` 认识（`Enter` 等同于认识） |
| 结算页 | `Enter` / `Esc` 立即关闭 |
| 练习 / 背单词 | 字母键输入；`Backspace` 删除；`Enter` 下一词 |
| 全局逃生 | `Ctrl + Alt + Esc` |

作答后会在判定结果上短暂停留再自动进入下一词，也可以直接按 `Space` / `Enter` 跳过等待。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面运行时 | Tauri 2.12（Rust 后端 + 系统 WebView2） |
| 界面 | Vue 3.5 + TypeScript 5.9 + Naive UI + Tailwind CSS v4 |
| 状态与路由 | Pinia 3、Vue Router 4（hash 模式） |
| 存储 | SQLite（`rusqlite` 静态编译，WAL 模式，schema v17） |
| 后端能力 | 调度、轮次、复习窗口、悬浮球、Kiosk、CSV、词典、托盘、开机自启、字幕解析与高亮、取流代理、语境包压缩 |
| AI 调用 | `reqwest`（rustls）走 OpenAI 兼容 Chat Completions，服务商 / 模型配置与翻译缓存都在本地 |
| 视频与压缩包 | `hls.js`（前端）+ Rust 取流代理；`zip`（deflate）做语境包、`flate2`（gzip）发布内置词书 |
| 前后端通信 | Tauri command + 事件，渲染层通过 `window.ganci` 类型化封装调用 |
| Tauri 插件 | single-instance、autostart、global-shortcut、dialog、opener |
| CSV | PapaParse（前端）+ `csv` / `encoding_rs`（Rust） |
| 词典 | 离线 JSON，源自 ECDICT；词书为 gzip 压缩 JSON，源自 english-vocabulary |
| 打包 | Tauri NSIS x64；网络受限时可用 `npm run build:installer` 出包 |

选择 `rusqlite`（bundled）而不是引入外部 SQLite DLL：数据库引擎直接编进 exe，安装后不依赖任何额外运行库；同步 API 对千级词条完全够用，WAL 也保证了弹窗调度与界面查询互不阻塞。WebView2 由 Windows 系统提供，因此安装包只有几 MB。

## 项目结构

```
赶词工/
├─ src-tauri/            # Tauri 桌面端
│  ├─ src/               # Rust：调度、轮次、复习窗口、悬浮球、桌面飘词、词典、词书、CSV、Kiosk、托盘
│  │                     #      + context（字幕 / 高亮 / 取流）、context_io（ZIP）、ai、translate、gloss
│  ├─ capabilities/      # Tauri 权限声明
│  ├─ icons/             # 应用图标
│  └─ tauri.conf.json    # 窗口、资源、NSIS 打包配置
├─ src/
│  ├─ renderer/          # Vue 3：复习台 / 背单词 / 词库 / 错词本 / 统计 / 设置 / 复习卡片 / 悬浮球
│  │                     #      + 语境学习（分组 / 播放 / 字幕 / 导入导出）、模型配置、桌面飘词
│  └─ shared/            # 前后端共用的类型与时间工具
├─ resources/
│  ├─ dictionary/        # 构建产物 words.json + meta.json
│  ├─ wordbooks/         # 六本内置词书 *.json.gz + manifest.json
│  ├─ kiosk-lock.ps1     # Kiosk 级低级键盘钩子
│  └─ tray.png
├─ scripts/              # 词典 / 词书构建、安装包构建、启动脚本
├─ samples/              # 示例 CSV
├─ download_ted.py       # 开发期语料下载器（不随包发布）
└─ docs/                 # PRD、UI 规范、截图、语境学习实现文档、视频素材清单
```

### 架构

```
┌─────────────────────────── Tauri / Rust ─────────────────────────────┐
│  scheduler ──▶ flow ──▶ review_windows ──▶ 复习 WebView              │
│      │          │  │                                                  │
│      │          │  ├──▶ floatball ──▶ 悬浮球 + 快捷菜单 WebView       │
│      │          │  └──▶ kiosk ──────▶ PowerShell 键盘钩子             │
│      │          └──▶ rounds ───────▶ SQLite（WAL）                    │
│  tray · autostart · single-instance · global-shortcut · CSV · 词典    │
│  wordbooks ─▶ SQLite；context ─▶ 字幕 / 高亮 / 取流；context_io ─▶ ZIP │
│  ai ─▶ OpenAI 兼容接口 ─▶ translate / gloss ─▶ 翻译缓存               │
└──────────────────────────────▲───────────────────────────────────────┘
                               │ Tauri command / event（类型化封装）
┌──────────────────────────────┴───────────────────────────────────────┐
│  渲染层 Vue 3：主页 · 背单词 · 词库 · 错词本 · 统计 · 设置 · 复习窗口 │
│              语境学习（组 / 播放 / 字幕）· 模型配置                  │
└──────────────────────────────────────────────────────────────────────┘
```

- 渲染层运行在 WebView2 中，不接触文件系统与数据库，所有能力通过 Tauri command 白名单暴露。
- 外部链接交给系统浏览器打开；窗口关闭意图统一由 Rust 端裁决：温和模式折算成一次延后，强制模式拒绝关闭。
- 单实例插件防止多个调度器同时弹窗；托盘与悬浮球都只是主进程状态的入口。
- 调度状态（下一轮时间、设定时刻、原因）通过事件推送给所有窗口，悬浮球圆环与快捷菜单进度始终一致。

### 数据模型

数据库位于 `%APPDATA%\赶词工\gancigong.db`（schema v17，启动时自动迁移）：

| 表 | 用途 |
| --- | --- |
| `lists` / `units` / `words` | 词表、单元与单词，单词按词表唯一；`lists.learn_order` 存单本词书的背词顺序 |
| `word_details` | 内置词书的扩展详情：音标、例句、真题、同近义、同根词、短语、记忆法 |
| `word_states` | 每个词的间隔（分钟）、到期时间、复习次数、遗忘次数、掌握时间 |
| `rounds` / `round_items` | 每轮复习与逐词作答记录，状态含 `done / aborted / skipped / empty / open` |
| `daily_wrongs` / `wrong_book` | 当日错词与错词本 |
| `learn_progress` | 背单词批次进度 |
| `delay_slots` | 按本地日期记录当日已用延后次数 |
| `events` | 逃生、Kiosk 锁定、导入、额度耗尽等关键事件 |
| `settings` | 时段、间隔、词数、模式、锁定强度、主题、悬浮球（位置 / 直径 / 图标）、桌面飘词、TTS、翻译模型与导入目录等配置 |
| `context_groups` / `context_materials` | 语境学习的组与集（视频来源、字幕副本路径、封面、延迟、上次播放） |
| `context_marks` | 在某集里标记过的词，仅记状态，不写排程 |
| `ai_providers` / `ai_models` | 服务商（Base URL + Key）与勾选的模型 |
| `context_translations` / `context_glosses` | 整句译文与逐词简注的本地缓存，键里带模型身份 |

## 本地开发

### 环境要求

- Windows 10 / 11（开发与打包的主线；Kiosk 锁定与 NSIS 打包仅支持 Windows）
- macOS 12+ 或 Linux x64 也能构建运行，见下文「跨平台构建（GitHub Actions）」
- Node.js 22+（推荐 24 LTS）
- Rust stable + MSVC 工具链（Visual Studio Build Tools 的「使用 C++ 的桌面开发」与 Windows SDK）
- 系统 WebView2 运行时（Windows 11 自带；Windows 10 可能需要安装）
- 首次安装依赖：`npm install`

`.npmrc` 使用 npmmirror 镜像加速依赖下载。

Rust 依赖可通过 `~/.cargo/config.toml` 配置国内镜像（如 rsproxy），不影响项目代码。

### 常用命令

```bash
npm install            # 安装依赖
npm run app            # 编译正式包并启动；源码没变就直接开（日常用这个）
npm run dev            # 开发模式：tauri dev + 热更新，改代码不用重启
npx tauri dev          # 同上，直接调 CLI 的写法
npm run typecheck      # 前端类型检查（vue-tsc）
cargo check --manifest-path src-tauri/Cargo.toml   # Rust 后端检查
npm run dict:build     # 重新生成离线词典（可选）
node scripts/build-wordbooks.mjs  # 重新生成内置词书（可选）
npx tauri build        # 编译 release 并打包 NSIS 安装包
npm run build:installer # 备用出包：用 npm 镜像的 NSIS 生成安装包
```

`npm run app` 之后想再打开、不重新编译：`npm run app:open`。桌面上的 `赶词工（启动）.cmd` 就是这个脚本（源码比 exe 新才会编译），`赶词工 · 开发模式.cmd` 走 `npm run dev`。

Tauri 官方打包会从 GitHub 下载 NSIS 工具链；网络受限时该步骤会失败。此时可先完成 release 编译，再执行 `npm run build:installer`，脚本会从 npmmirror 获取 NSIS 3.03，按同样的目录结构、快捷方式、卸载项和 WebView2 检测生成安装包。

> **别把前端预览当成应用**：`npm run dev:tauri` 只启动 Vite。用浏览器打开 `http://localhost:5273` 时，`window.ganci` 走的是 `src/renderer/src/tauri-mock.ts` 里的内存假数据——增删改都只在页面内存里，刷新即复原，也不会碰数据库（侧栏底部会显示「预览模式 · 改动不保存」）。要连真实 Rust 后端，用 `npx tauri dev` 或装出来的 exe。

安装包输出位置：

```
src-tauri/target/release/bundle/nsis/赶词工_0.6.0_x64-setup.exe
```

仓库 `releases/` 目录也保留同一份安装包，便于直接从仓库下载；最新版也可以从 [GitHub Releases](https://github.com/RayJenson/gancigong/releases/latest) 下载。Release 附件名为 `gancigong_0.6.0_x64-setup.exe`——GitHub 会剥离资产名里的非 ASCII 字符，与本地中文文件名内容完全一致。

如果设置了 `CARGO_TARGET_DIR`，则在对应目录的 `release/bundle/nsis/` 下。安装包未签名，首次双击运行时 Windows 可能弹出 SmartScreen 提示。

### 跨平台构建（GitHub Actions）

`.github/workflows/build-macos-linux.yml` 负责 macOS 与 Linux：在原生环境编译，不用本机养交叉工具链。

- 触发方式：推 `v*` 标签时自动构建并追加到该标签的 Release；也可以在 Actions 页面手动 Run workflow（填已有的 tag 就挂到那个 Release，留空只存为 workflow 产物）
- macOS 走 `universal-apple-darwin`，一个 dmg 同时覆盖 Intel 与 Apple Silicon
- Linux 用 `ubuntu-22.04` + WebKitGTK 4.1，产出 `AppImage` 与 `deb` 两种
- 上传到 Release 时文件名统一转成 ASCII（`gancigong_0.6.0_universal.dmg` 等），否则 GitHub 会把中文剥掉
- macOS 包既没签名也没公证：首次打开需要右键「打开」，或 `xattr -dr com.apple.quarantine /Applications/赶词工.app`。要做正式分发得配 `APPLE_CERTIFICATE`、`APPLE_ID` 等 secrets
- Rust 侧的 Win32 调用全部在 `#[cfg(windows)]` 门控内，其它平台走 fallback；加新的平台相关代码时保持这个习惯，否则这两个 job 会直接红

### 开发期验收探针

开发时还有一组不参与打包、也不进版本库的探针：它们通过 WebView2 远程调试端口（`9222`）在真实窗口里执行脚本、读取 IPC 结果，覆盖空轮、额度、SRS、导入、Kiosk 自检、悬浮球与缩放等场景。这些探针只留在开发机上（`.gitignore` 里的 `scripts/*-probe.mjs` 等），不随仓库分发。

PowerShell：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
npx tauri dev
# 用任意 CDP 客户端连 9222 即可执行表达式
```

## 数据与隐私

- 排程、词库、统计、字幕解析与高亮匹配全部在本机完成，没有账号、云同步或埋点。
- 出站请求只有两类，都是可关闭、用完即走的：
  - **发音**：优先微软 Edge 在线语音，连不上时退到有道词典发音，只发送当前单词文本；音频缓存在本机 `tts/` 目录，两个引擎都不可用时退回系统自带语音。可分别关闭，网络不通时可给语音单独配 HTTP 代理。
  - **AI 翻译 / 逐词简注**：默认关闭。只有你在设置里加了服务商、填了 Key、勾选了模型并点「整句译文」后才会发请求，内容是字幕句子和要注释的词，发往**你自己配置的服务商**。Key 只存在本机 SQLite。缓存也在本地，同一句不重复发送；换模型会重新请求。
- 网络视频由第三方平台在 iframe 里播放，软件不下载、不缓存视频本身；字幕副本是你自己导入的文本，只存进本机数据目录。
- 卸载时默认保留 `%APPDATA%\赶词工\gancigong.db`，重装后可以接着用；需要彻底清除时手动删除该目录。

## 已知边界

- **Windows 是唯一完整验证过的平台。** macOS / Linux 由 GitHub Actions 用同一份源码在原生环境构建（dmg / AppImage / deb），词库、复习、飘词、悬浮球等基础功能可用；但 Kiosk 强制锁定依赖 PowerShell 与 Win32 键盘钩子，只在 Windows 上有效，鼠标穿透、窗口置顶、透明背景这些桌面行为在非 Windows 上也还没逐一实测。
- **`Ctrl + Alt + Del` 无法屏蔽。** 它由 winlogon 处理，任何用户态钩子都拦不住，这是设计上的最后退路。
- **Kiosk 键盘钩子可能触发个别杀软提示。** 属于正常现象；应用级锁定不碰系统快捷键，没有这个风险。
- **强制全屏不是防作弊系统。** 应用级锁定仍允许 Alt+Tab 离开，只是会把这轮记为中断；Kiosk 级也只拦截常见组合键。
- **词典覆盖有限。** 内置的是考试高频词表，生僻词或专业词可能查不到，会标记为「待补充释义」。
- **网络视频字幕无法同步。** iframe 跨域读不到播放进度，网络地址的字幕只能手动对照；本地视频 / 本地 m3u8 才按时间轴自动滚。
- **AI 翻译依赖你自己的 Key 和额度。** 服务商可用性、内容审核策略、计费都由对方决定；被拦时会提示原因，不影响其他句子，也不影响离线高亮。
- **内置词书数据来自第三方。** 六本书源自 english-vocabulary（BSD-3-Clause），与 ECDICT 离线词典是两套数据源，释义风格可能不一致；单词详情优先显示你自己词书里的释义。
- **安装包未签名。** 首次运行时 SmartScreen 可能提示，属于正常现象。

## 更新日志

### 0.6.0

- **桌面飘词**：屏幕顶部一条鼠标穿透的飘词带，随机把错词 / 待复习 / 今日新学横穿过去；悬停原地停住并浮出释义，点词跳详情；轨道排队、全屏抑制、复习让位、托盘静默 1 小时，1–3 轨与字号 / 颜色 / 描边 / 速度均可调
- **悬浮球可调大小**：直径 32–96px（默认 46px，原来是写死的 54px 球 / 72px 窗口），球始终占窗口 75%、其余留给倒计时环，改尺寸以球心为基准重排并重新吸附进工作区
- **悬浮球自定义图标**：选图后弹出圆形裁剪框，支持拖动平移与滚轮 / 滑杆缩放，确定后按圆取景存成 256×256 透明 PNG，随时可恢复默认软件图标；设置页有按真实直径渲染的预览
- **修复**：悬浮球倒计时环的高亮色用了设计系统里琥珀色高亮的 `--accent`，画出来是土黄；改为跟随主题色的 `--brand`，轨道与快捷菜单进度条一并换掉暖色，不再和主题色打架

### 0.5.0

- **内置词书**：初中 / 高中 / 四级 / 六级 / 考研 / 托福六本共 30,677 词随包发布，首次启动自动导入，附例句、真题、同近义词、同根词与记忆法
- **语境学习**：自己的视频 + 自己的字幕，只高亮词库里的词；分组追剧、SRT / VTT / TXT 解析、滚动字幕清洗、逐词时间轴、字幕延迟、画面截图、点词入错词本
- **AI 模型配置**：服务商 + 模型两层管理，OpenAI 兼容接口拉模型、测连通性
- **AI 翻译与简注**：整句译文与逐词中文简注，按「模型 + 原文」缓存，默认关闭
- **语境包导入导出**：ZIP 打包字幕 / 封面 / 本地视频，导入前体检空间，进度可见
- 数据库升级到 schema v17，新增词书详情、语境材料、模型配置与翻译缓存相关表

### 0.4.0

- **主页重构**：今日新词、复习倒计时、错词本、工具入口、最近轮次一屏结束，倒计时与世界对齐到同一份调度状态
- **单词查询**：顶部搜索框中英文双向查离线词典，新增单词详情页（音标、释义、词形变化、学习状态、所属词书），可一键加入词书
- **词书视角**：每本词书独立详情页，支持单本背词顺序（跟随全局 / 录入 / 字母 / 随机）、每日新词量与学完日期预估
- **TTS 发音**：优先 Edge 神经语音（12 种美音 / 英音 / 澳音），不可达时退到有道发音、再退系统语音；音频缓存在本机，可单独走 HTTP 代理
- **练习巩固扩展**：翻卡、看词选义、看中文选词、全拼默写、听词辨义 5 种练法
- **更新检查**：设置页可查 GitHub Releases 最新版本号，只提示、不静默安装
- **品牌图标**：启用「书本 + 秒表」新图标，并改用原生 DIB 多尺寸 ICO（16~256 共 9 档），修掉任务栏 / 托盘被强制缩放导致的模糊

### 0.3.0

- 新增 Word 文档 / VS Code / CMD 终端三套伪装皮肤，背单词与复习弹窗共用
- 伪装皮肤内可用 1 / 2 / 9 / M / P 完成认识、不认识、太简单、更多与发音

### 0.2.0

- 新增「练习巩固」页：自由练习，不写排程、不计入复习进度
- 完善取词范围与轮次间隔，修复作答耗时把下一轮挤到刚关窗之后的问题

## 许可

本项目使用 [GNU General Public License v3.0](LICENSE.txt)（GPL-3.0）。

你可以自由使用、修改和分发，但分发衍生作品时需要遵守：

- 衍生作品整体以 GPL-3.0 授权，不能附加额外限制
- 向接收者提供完整、可编译的对应源码
- 附带本许可证副本，保留原始版权声明
- 修改过的文件要显著标注「已修改」
- 通过网络提供修改后的程序时，同样需要提供源码

第三方资源（各自遵循原始许可证，完整清单与归属见 [NOTICE](NOTICE)）：

- [Tauri](https://github.com/tauri-apps/tauri) 及官方插件（MIT / Apache-2.0）——桌面运行时
- [rusqlite](https://github.com/rusqlite/rusqlite) / SQLite（MIT / Public Domain）——本地存储
- [Vue](https://github.com/vuejs/core)、[Pinia](https://github.com/vuejs/pinia)、[Vue Router](https://github.com/vuejs/router)、[Naive UI](https://github.com/tusen-ai/naive-ui)、[Tailwind CSS](https://github.com/tailwindlabs/tailwindcss)、[PapaParse](https://github.com/mholt/PapaParse)（均为 MIT）——界面与 CSV
- [TinyMCE](https://github.com/tinymce/tinymce)（GPL-2.0-or-later）、[CodeMirror 6](https://codemirror.net)（MIT）——伪装皮肤里的编辑器
- [ECDICT](https://github.com/skywind3000/ECDICT) / `cdict_query`（MIT）——离线词典数据源
- [english-vocabulary](https://github.com/KyleBing/english-vocabulary)（BSD-3-Clause）——内置词书数据源
- [hls.js](https://github.com/video-dev/hls.js)（Apache-2.0）——本地 m3u8 播放；`zip` / `flate2`（MIT / Apache-2.0）——语境包与词书压缩

---

<div align="center">
  <sub>赶词工 · 别让单词等你</sub>
</div>
