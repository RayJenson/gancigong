#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
TED 演讲下载器 —— 输入链接，下载视频 + 英文字幕（VTT）

用法:
    python download_ted.py <TED_URL>
    python download_ted.py                          # 交互式输入链接
    python download_ted.py <URL> --proxy http://127.0.0.1:7897
    python download_ted.py <URL> --no-proxy
    python download_ted.py <URL> --output-dir D:/somewhere
    python download_ted.py <URL> --format hls-1014+hls-audio0-high   # 指定 480p

依赖:
    yt-dlp、ffmpeg（脚本会自动在 PATH 和常见位置查找）

设计要点（都是踩坑换来的）:
    1. 代理: 默认 http://127.0.0.1:7897。环境变量里那个往往是内网代理，不通外网
    2. 视频: 必须 --keep-fragments，否则合并后逐片删除会触发环境的批量删除保护
             进程会在 47% 被杀掉，留一地 .part 碎片
    3. 临时目录: 在工作区内下载合并，完成后只把成品搬到下载目录，不污染用户目录
    4. 字幕: 用 ffmpeg 直接读 m3u8，比 yt-dlp 逐片下载快且完整（只下 en 一种）
    5. 格式: TED 的 progressive 直链会 403，只能走 HLS 分片路线
    6. 并发: 8 分片并发，394MB 的 1080p 约 3 分钟下完
    7. TEDx: 部分 TEDx 演讲实际托管在 YouTube，默认客户端会触发反机器人验证，
             改用 tv_embedded 客户端，并锁定 1080p H.264 + 英语原声音轨
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import urlparse

# ---------- 默认配置 ----------
DEFAULT_PROXY = "http://127.0.0.1:7897"
DEFAULT_FORMAT = "bv*+ba/b"          # TED 自家 HLS：最佳视频 + 最佳音频
# YouTube 托管（TEDx）用：1080p H.264 + 英语 AAC 原声，避免被自动选成西语配音或 VP9 Premium
YOUTUBE_FORMAT = (
    "bv*[height<=1080][vcodec^=avc1]+ba[language^=en][acodec^=mp4a]"
    "/bv*[height<=1080]+ba[language^=en]/bv*[height<=1080]+ba/b"
)

# 常见安装位置（按优先级，找不到就用 PATH）
YTDLP_CANDIDATES = [
    Path.home() / ".workbuddy/binaries/python/versions/3.13.12/Scripts/yt-dlp.exe",
    Path.home() / ".workbuddy/binaries/python/versions/3.13.12/Scripts/yt-dlp",
]
FFMPEG_CANDIDATES = [
    Path("D:/ffmpeg-n8.0-latest-win64-gpl-8.0/bin/ffmpeg.exe"),
]


def eprint(*args, **kwargs):
    """打印到 stderr，便于和脚本最终结果区分。"""
    print(*args, file=sys.stderr, **kwargs)


def resolve_ytdlp():
    """找到 yt-dlp 的调用命令（列表形式）。"""
    exe = shutil.which("yt-dlp")
    if exe:
        return [exe]
    for c in YTDLP_CANDIDATES:
        if c.is_file():
            return [str(c)]
    return [sys.executable, "-m", "yt_dlp"]


def resolve_ffmpeg():
    """找到 ffmpeg.exe 路径，顺带返回它所在目录（给 yt-dlp 做合并工具）。"""
    exe = shutil.which("ffmpeg")
    if exe:
        return Path(exe)
    for c in FFMPEG_CANDIDATES:
        if c.is_file():
            return c
    return None


def clean_name(text):
    """清掉 Windows 文件名里的非法字符。"""
    text = re.sub(r'[<>:"/\\|?*]', " ", text)
    text = "".join(ch for ch in text if ord(ch) >= 32)
    return re.sub(r"\s+", " ", text).strip()


def get_downloads_dir():
    """用户下载目录。"""
    if os.name == "nt":
        return Path(os.environ.get("USERPROFILE") or Path.home()) / "Downloads"
    return Path.home() / "Downloads"


def run(cmd, capture=False):
    """执行命令。capture=True 时收集输出，否则实时显示进度。"""
    if capture:
        return subprocess.run(
            cmd, capture_output=True, text=True,
            encoding="utf-8", errors="replace",
        )
    return subprocess.run(cmd)


def ytdlp_cmd(base, proxy):
    cmd = list(base)
    if proxy:
        cmd += ["--proxy", proxy]
    return cmd


def fetch_info(ytdlp, url, proxy):
    """解析视频信息；带代理失败时自动尝试直连。返回 (info, 实际可用代理)。"""
    args = ["-j", "--skip-download", "--no-warnings", "--retries", "3"]
    if "youtube.com" in url or "youtu.be" in url:
        args += ["--extractor-args", "youtube:player_client=tv_embedded"]
    args.append(url)
    r = run(ytdlp_cmd(ytdlp, proxy) + args, capture=True)
    if r.returncode != 0 and proxy:
        eprint("[!] 带代理解析失败，尝试直连…")
        r2 = run(ytdlp_cmd(ytdlp, None) + args, capture=True)
        if r2.returncode == 0:
            r, proxy = r2, None
    if r.returncode != 0:
        raise RuntimeError(f"无法解析视频页面:\n{r.stderr[-1500:]}")
    return json.loads(r.stdout), proxy


def is_youtube_hosted(info):
    """判断演讲是否实际托管在 YouTube（常见于 TEDx）。"""
    return (
        info.get("extractor_key") == "Youtube"
        or "youtube.com" in (info.get("webpage_url") or "")
    )


def english_subtitle_url(info):
    """从 yt-dlp 的 JSON 里找英文字幕 m3u8 地址。"""
    for key in ("subtitles", "automatic_captions"):
        group = info.get(key) or {}
        for lang in ("en", "en-orig", "en-US"):
            for entry in group.get(lang) or []:
                url = entry.get("url", "")
                if "m3u8" in url or entry.get("ext") in ("vtt", "srt"):
                    return url
    return None


def download_subtitle(ffmpeg, ytdlp, url, proxy, m3u8, out_path, tmp, youtube=False):
    """下载英文字幕。TED 自家 m3u8 用 ffmpeg 直拉；YouTube 走 yt-dlp。"""
    # YouTube 的 timedtext 是带签名的 srt 接口，ffmpeg 不会处理，直接用 yt-dlp
    if ffmpeg and m3u8 and "timedtext" not in m3u8:
        cmd = [str(ffmpeg), "-y", "-loglevel", "error"]
        if proxy:
            cmd += ["-http_proxy", proxy]
        cmd += ["-allowed_extensions", "ALL", "-i", m3u8, "-c", "copy", str(out_path)]
        r = run(cmd, capture=True)
        if r.returncode == 0 and out_path.exists() and out_path.stat().st_size > 100:
            return True
        eprint(f"[!] ffmpeg 拉字幕失败，回退 yt-dlp: {r.stderr[-400:]}")

    cmd = ytdlp_cmd(ytdlp, proxy)
    if youtube:
        cmd += ["--extractor-args", "youtube:player_client=tv_embedded"]
    cmd += [
        "--skip-download", "--write-subs", "--write-auto-subs",
        "--sub-langs", "en", "--sub-format", "vtt",
        "-o", str(tmp / "sub.%(ext)s"), url,
    ]
    r = run(cmd, capture=True)
    for f in tmp.glob("sub*.vtt"):
        if f.stat().st_size > 100:
            shutil.move(str(f), str(out_path))
            return True
    return False


def download_video(ytdlp, ffmpeg, url, proxy, fmt, tmp, youtube=False):
    """下载并合并视频。8 并发 + keep-fragments，避开删除保护。"""
    cmd = ytdlp_cmd(ytdlp, proxy) + ["--no-warnings"]
    if youtube:
        # 默认 web 客户端会被要求登录，tv_embedded 可正常拿到 1080p
        cmd += ["--extractor-args", "youtube:player_client=tv_embedded"]
    cmd += [
        "--keep-fragments",           # 关键：不删分片，不触发批量删除保护
        "--concurrent-fragments", "8",
    ]
    if ffmpeg:
        cmd += ["--ffmpeg-location", str(ffmpeg.parent)]
    cmd += [
        "-f", fmt,
        "--merge-output-format", "mp4",
        "-o", str(tmp / "video.%(ext)s"),
        url,
    ]
    r = run(cmd)                      # 实时显示下载进度
    if r.returncode != 0:
        raise RuntimeError("视频下载失败（详见上方 yt-dlp 输出）")
    final = tmp / "video.mp4"
    if not final.exists():
        raise RuntimeError("合并后的 video.mp4 未找到")
    return final


def main():
    ap = argparse.ArgumentParser(description="下载 TED 视频 + 英文字幕")
    ap.add_argument("url", nargs="?", help="TED 演讲链接")
    ap.add_argument("--proxy", default=DEFAULT_PROXY, help=f"代理地址（默认 {DEFAULT_PROXY}）")
    ap.add_argument("--no-proxy", action="store_true", help="不使用代理，直连")
    ap.add_argument("--format", default=None,
                    help=f"yt-dlp 格式（TED 默认 {DEFAULT_FORMAT}；YouTube 默认 {YOUTUBE_FORMAT}）")
    ap.add_argument("--output-dir", help="输出目录（默认用户下载目录）")
    args = ap.parse_args()

    url = args.url or input("请输入 TED 演讲链接: ").strip()
    parsed = urlparse(url)
    host = parsed.netloc.lower()
    allowed = ("ted.com", "youtube.com", "youtu.be")
    if parsed.scheme not in ("http", "https") or not any(h in host for h in allowed):
        eprint("[x] 这不像是一个 TED / YouTube 链接")
        return 1

    proxy = None if args.no_proxy else args.proxy
    ytdlp = resolve_ytdlp()
    ffmpeg = resolve_ffmpeg()
    if not ffmpeg:
        eprint("[!] 没找到 ffmpeg，字幕将回退到 yt-dlp 下载")

    eprint("[1/4] 解析视频信息…")
    info, proxy = fetch_info(ytdlp, url, proxy)
    title = info.get("title", "TED Talk")
    uploader = info.get("uploader", "")
    youtube = is_youtube_hosted(info)
    dl_url = info.get("webpage_url") if youtube and info.get("webpage_url") else url
    fmt = args.format or (YOUTUBE_FORMAT if youtube else DEFAULT_FORMAT)
    eprint(f"      标题: {title}")
    eprint(f"      讲者: {uploader}")
    eprint(f"      源站: {'YouTube (TEDx)' if youtube else 'TED 自家 HLS'}")
    eprint(f"      线路: {proxy or '直连'}")

    out_dir = Path(args.output_dir).expanduser() if args.output_dir else get_downloads_dir()
    out_dir.mkdir(parents=True, exist_ok=True)
    base = clean_name(f"TED - {uploader} - {title}".strip(" -"))
    dst_video = out_dir / f"{base}.mp4"
    dst_sub = out_dir / f"{base}.en.vtt"

    # 临时目录放在脚本所在目录下，合并完只搬成品出来
    tmp_root = Path(__file__).resolve().parent / ".ted_dl_tmp"
    tmp_root.mkdir(parents=True, exist_ok=True)
    tmp = Path(tempfile.mkdtemp(prefix="job_", dir=tmp_root))

    try:
        eprint("[2/4] 下载英文字幕…")
        m3u8 = english_subtitle_url(info)
        sub_ok = False
        # YouTube 偶尔不返回字幕清单，但仍可直接让 yt-dlp 拉自动字幕
        if m3u8 or youtube:
            sub_ok = download_subtitle(ffmpeg, ytdlp, dl_url, proxy, m3u8, dst_sub, tmp, youtube)
        eprint(f"      字幕: {'OK' if sub_ok else '未找到英文字幕'}")

        eprint("[3/4] 下载视频（1080p，视源站与网速约需几分钟）…")
        video = download_video(ytdlp, ffmpeg, dl_url, proxy, fmt, tmp, youtube)
        shutil.move(str(video), str(dst_video))

        eprint("[4/4] 清理临时分片…")
        print(f"视频: {dst_video}")
        print(f"字幕: {dst_sub if sub_ok else '(无)'}")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    return 0


if __name__ == "__main__":
    sys.exit(main())
