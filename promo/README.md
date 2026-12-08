# 赶词工 · 宣传片（Remotion 工程）

2 分 50 秒 / 1920×1080 / 30fps。全部由代码生成，界面素材是**真实前端截屏**（无头 Chrome 打开 Vite mock 模式拍的），
需要真实录屏的段落留成了纯白占位板，后期直接替换。

分镜与文案见 [`../docs/PROMO-SCRIPT.md`](../docs/PROMO-SCRIPT.md)。

## 命令

```bash
cd promo
npm install                      # 只有第一次需要

node shoot.mjs                   # 截主界面：主页/设置/统计/复习/悬浮球/快捷菜单
node shoot-words.mjs             # 换 12 个单词重拍复习界面（快剪段素材）
node make-sfx.mjs                # 合成音效，无外部素材
npx remotion studio src/index.ts # 预览 / 拖时间线（推荐先用这个改）
npx remotion render src/index.ts Promo out/gancigong-promo.mp4 --codec h264 --crf 17
```

截图脚本依赖本机 Chrome；如果路径不同，改 `shoot.mjs` / `shoot-words.mjs` 里的 `CHROME` 常量。
截图前必须先跑 `npm run dev:tauri`（仓库根目录，端口 5273）——脚本抓的是浏览器里的 mock 数据，
不会碰你的数据库。

## 时间线

| 帧 | 时间 | 段落 | 文件 |
| --- | --- | --- | --- |
| 0 | 0:00 | 清算：纯白底黑字，9 张卡 | `scenes/Opening.tsx` |
| 1260 | 0:42 | 反转：黑屏一句问句 | `scenes/Question.tsx` |
| 1320 | 0:44 | 19:58 桌面（录屏占位） | `scenes/Desktop.tsx` |
| 1560 | 0:52 | 强制复习：压屏 / 关不掉 / 额度 / 24 词快剪 / 结算 | `scenes/Takeover.tsx` |
| 3300 | 1:50 | 为什么：设置一次 → 遗忘阶梯 → 悬浮球 | `scenes/Why.tsx` |
| 4080 | 2:16 | 诚实：逃生键 / 三无 / 已知边界 | `scenes/Honest.tsx` |
| 4740 | 2:38 | 收尾：白底黑字 + 字标 | `scenes/Closing.tsx` |

改时长：先改 `Promo.tsx` 里的 `TOTAL` 和各 `<Sequence>`，再对齐 `Takeover.tsx` 顶部的 `B` 节拍表。

## 录屏占位怎么替换

片子里有 **1 段**真正的录屏需求：`SHOT A`（19:58 桌面日常）。它在 `Desktop.tsx` 与 `Takeover.tsx` 里
各出现一次，都通过 `ShotPlaceholder` 渲染。

替换步骤：

1. 把录屏导成 `public/shots/desktop.mp4`（1920×1080，60fps，8 秒以上，含任务栏与真实时间）
2. 在 `Desktop.tsx` / `Takeover.tsx` 里把 `<ShotPlaceholder ... />` 换成
   `<OffthreadVideo src={staticFile('shots/desktop.mp4')} muted />`
3. 注意 `Takeover.tsx` 里它要留在最底层——复习窗口是压在上面的图层，别调换顺序

其余界面全部是真实截图，不需要重录。想换词、换主题色，重跑 `shoot-words.mjs` 同名覆盖即可。

## 音效

`public/sfx/` 下 8 个 WAV 全部由 `make-sfx.mjs` 现场合成，没有版权问题：
`type` 打字、`thump` 低频闷响、`tick` 秒针、`whoosh` 划过、`beep` 到点、`lock` 落锁、`riser` 推进、`drone` 铺底。

想换成真实音源，保留文件名直接替换即可，代码里的音量配比是按这几个音色调的。

## 已知取舍

- 快剪段 24 个词循环使用 12 张真实截图 + 4 张答错状态，靠计数器与计时器撑住「24 个词」的叙事；
  真要 24 个不同单词，把 `shoot-words.mjs` 的 `WORDS` 补到 24 条重跑即可。
- 结算页是图形重建（大字号 24/24），因为单卡 mock 一进就自动结算，截不到稳定的 24 词结算态。
- 白场保留极轻的颗粒（0.018）与压边，避免纯色死板；需要绝对纯白把 `Opening.tsx` 里的 `<Grain />` 删掉即可。
