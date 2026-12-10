# YouTube CC 授权英语学习视频候选清单

> 筛选时间：2026-12-08
> 筛选方式：YouTube 官方 CC 筛选器（`sp=EgIwAQ%3D%3D`）+ yt-dlp 验证
> 代理：`http://127.0.0.1:7897`
> yt-dlp 位置：`.cache/yt-dlp.exe`

## 重要前提：授权判断的坑

YouTube 的 CC 筛选器**不等于可靠授权**。搜索结果里大量是搬运号（"Speeches In English"、"web hosting"、"Motivational English Speeches" 等），
他们把奥巴马、艾玛·沃森、乔布斯的演讲搬过来，自己标一个 CC BY——**这是无效授权**，原始版权并未授予他们转授权的权利。

真正可用于 GPL 软件的只有两类：
- **公共领域（Public Domain）**：版权过期或政府作品
- **CC BY（署名）**：需在使用时标注作者，与 GPL 兼容

**明确排除**：TED / TEDx 演讲是 CC BY-NC-ND（禁止演绎），逐行翻译属于演绎行为，不能用。

## 一、推荐候选（授权相对干净 + 适合英语学习）

| 视频 ID | 时长 | 频道 | 标题 | 授权判断 | 字幕 |
|---|---|---|---|---|---|
| `Ld5X3C_8OdM` | 8:19 | VOA Learning English | Instructional Classroom Language | 美国政府资助机构，内容多为 PD / CC BY | 仅 en-US 自动字幕 |
| `GAIkmCyMgNE` | 1:40 | PublicResourceOrg | Eleanor Roosevelt Addressing the UN General Assembly | 历史影像，公有领域可能性高 | en-orig / en 字幕轨 |
| `8lZWpSDMJF8` | 3:17 | Wikimedia Foundation | Wikimedia Foundation's speech at the UN | Wikimedia 官方，授权透明 | en-orig / en 字幕轨 |
| `BNqo0dl9wMs` | 1:47 | Iowa State University | Speaking and Technology (Part 8) | 大学官方账号，教育内容 | 待验证 |
| `NJcBSE5QMQ0` | 4:41 | Khan Academy India | Brain (parts & functions) | 注意：Khan Academy 多为 CC BY-NC-SA，**与 GPL 不兼容** | 待验证 |

## 二、次选候选（机构账号，但内容偏长或非英语场景）

| 视频 ID | 时长 | 频道 | 标题 | 备注 |
|---|---|---|---|---|
| `1O3ghiyirvU` | 44:33 | World Economic Forum | Jack Ma: Davos 2015 | 英文演讲，但太长 |
| `HhljUdMUbs0` | 10:21 | European Central Bank | Macron Speech | 法语，不适合 |
| `4m6wzOlQ6fg` | 11:57 | EPFL Library | Coffee Lecture #06: Creative Commons | 英语，讲 CC 本身 |
| `xVxZ2HeMn9o` | 10:37 | PM Canada Archives | UN General Assembly Remarks | 政治演讲 |
| `Ch8kXlDimBU` | 9:31 | Prime Minister of Canada | UN Remarks | 政治演讲 |

## 三、明确排除（无效授权或协议冲突）

- **搬运号演讲**：`qABhOV9KRy8`、`fqIJgUFbVss`、`1lJ5vJJk7OM`、`ORu1epVChw4`、`wH9x2RwHP_I`、`Q3rYlgqsfNE`、`bpXBhy1Easw`、`zkczDkbaE68` —— 均为搬运他人演讲，授权无效
- **TED / TEDx**：`P39LuHyehcA`、`HeRus3NVbwE`、`h2rp9_hOe_w`、`RQaW2bFieo8`、`0y4FKH1cQNM` —— CC BY-NC-ND，禁止演绎
- **敏感政治人物**：Hitler、Gaddafi 相关 —— 不适合，且授权存疑
- **Khan Academy 主站**：CC BY-NC-SA，与 GPL-3.0 不兼容

## 下载命令（你自己执行）

```bash
# 设置 yt-dlp 路径（Windows PowerShell）
$yt = "D:\编程开发\VibeCoding\赶词工\.cache\yt-dlp.exe"
$proxy = "http://127.0.0.1:7897"
$dest = "D:\英语语料"

# 只下字幕（推荐先试这个，验证质量）
& $yt --proxy $proxy --skip-download --write-auto-subs --write-subs `
     --sub-langs "en.*" --sub-format srt -o "$dest\%(title)s.%(ext)s" `
     "https://www.youtube.com/watch?v=Ld5X3C_8OdM"

# 下视频 + 字幕（360p 省体积）
& $yt --proxy $proxy -f "best[height<=360]+bestaudio/best[height<=360]" `
     --write-auto-subs --write-subs --sub-langs "en.*" --sub-format srt `
     -o "$dest\%(title)s.%(ext)s" `
     "https://www.youtube.com/watch?v=8lZWpSDMJF8"
```

## 下一步建议

1. 先跑下载命令，检查字幕质量（自动字幕有滚动重叠，需清洗）
2. 对候选视频逐个访问 YouTube 视频页，在 "Show more" 里确认授权声明
3. 确认无误后，再决定是否内置到软件
