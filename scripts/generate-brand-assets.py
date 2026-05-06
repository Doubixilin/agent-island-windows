from __future__ import annotations

from collections import deque
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
MARKETING = ROOT / "docs" / "marketing" / "xiaohongshu"
SOURCE = MARKETING / "source-real-ui"
ICON_DIR = ROOT / "src-tauri" / "icons"
APP_ICON = ROOT / "src" / "assets" / "icons" / "agent-island.png"

W, H = 1080, 1440
TEXT = (246, 250, 255)
MUTED = (178, 191, 205)
BLUE = (116, 197, 238)
CYAN = (132, 235, 213)
ORANGE = (236, 147, 70)
PURPLE = (174, 157, 236)
RED = (222, 105, 112)


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    candidates = [
        r"C:\Windows\Fonts\msyhbd.ttc" if bold else r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\arialbd.ttf" if bold else r"C:\Windows\Fonts\arial.ttf",
    ]
    for item in candidates:
        path = Path(item)
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def text_size(draw: ImageDraw.ImageDraw, text: str, f: ImageFont.FreeTypeFont) -> tuple[int, int]:
    box = draw.textbbox((0, 0), text, font=f)
    return box[2] - box[0], box[3] - box[1]


def fit_font(draw: ImageDraw.ImageDraw, text: str, max_width: int, size: int, bold: bool = False, min_size: int = 18):
    current = size
    while current >= min_size:
        f = font(current, bold)
        if text_size(draw, text, f)[0] <= max_width:
            return f
        current -= 2
    return font(min_size, bold)


def draw_fit(draw: ImageDraw.ImageDraw, xy, text: str, max_width: int, size: int, fill=TEXT, bold: bool = False, anchor=None):
    draw.text(xy, text, fill=fill, font=fit_font(draw, text, max_width, size, bold), anchor=anchor)


def wrap_lines(draw: ImageDraw.ImageDraw, text: str, max_width: int, f: ImageFont.FreeTypeFont) -> list[str]:
    lines: list[str] = []
    for raw in text.split("\n"):
        current = ""
        for char in raw:
            trial = current + char
            if text_size(draw, trial, f)[0] <= max_width:
                current = trial
            else:
                if current:
                    lines.append(current)
                current = char
        if current:
            lines.append(current)
    return lines


def draw_wrapped(draw: ImageDraw.ImageDraw, xy, text: str, max_width: int, size: int, fill=MUTED, bold: bool = False, gap: int = 10):
    f = font(size, bold)
    x, y = xy
    for line in wrap_lines(draw, text, max_width, f):
        draw.text((x, y), line, fill=fill, font=f)
        y += size + gap
    return y


def canvas() -> Image.Image:
    img = Image.new("RGBA", (W, H), (8, 13, 20, 255))
    glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(glow)
    d.ellipse((610, -210, 1250, 440), fill=(66, 142, 186, 48))
    d.ellipse((-280, 920, 430, 1580), fill=(70, 104, 155, 34))
    img.alpha_composite(glow.filter(ImageFilter.GaussianBlur(58)))
    return img


def rounded(draw: ImageDraw.ImageDraw, box, radius: int, fill, outline=None, width: int = 1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def card(draw: ImageDraw.ImageDraw, box, title: str, body: str, color=BLUE):
    x1, y1, x2, y2 = box
    rounded(draw, box, 30, (25, 33, 43, 230), (*color, 105), 2)
    draw.ellipse((x1 + 28, y1 + 38, x1 + 52, y1 + 62), fill=color)
    draw_fit(draw, (x1 + 76, y1 + 23), title, x2 - x1 - 110, 29, TEXT, True)
    draw_wrapped(draw, (x1 + 76, y1 + 66), body, x2 - x1 - 120, 23, MUTED)


def app_icon_image(size: int) -> Image.Image:
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    s = size / 1024

    def p(v: int) -> int:
        return round(v * s)

    rounded(d, (p(82), p(150), p(942), p(874)), p(230), (17, 25, 34), (112, 180, 218, 150), p(18))
    rounded(d, (p(198), p(328), p(826), p(696)), p(150), (38, 54, 67), (181, 219, 240, 100), p(12))
    rounded(d, (p(260), p(384), p(444), p(568)), p(48), (92, 178, 222), None, 1)
    d.ellipse((p(294), p(420), p(338), p(464)), fill=(226, 250, 255, 210))
    rounded(d, (p(474), p(444), p(742), p(552)), p(54), (13, 24, 34), (109, 188, 230, 170), p(10))
    d.ellipse((p(522), p(480), p(560), p(518)), fill=(178, 230, 255))
    d.ellipse((p(652), p(480), p(690), p(518)), fill=(178, 230, 255))
    rounded(d, (p(584), p(496), p(628), p(510)), p(7), (72, 126, 160), None, 1)
    return img


def save_app_icon():
    ICON_DIR.mkdir(parents=True, exist_ok=True)
    APP_ICON.parent.mkdir(parents=True, exist_ok=True)
    base = app_icon_image(1024)
    base.save(APP_ICON)
    base.save(ICON_DIR / "icon.png")
    base.resize((32, 32), Image.Resampling.LANCZOS).save(ICON_DIR / "32x32.png")
    base.resize((128, 128), Image.Resampling.LANCZOS).save(ICON_DIR / "128x128.png")
    base.resize((256, 256), Image.Resampling.LANCZOS).save(ICON_DIR / "128x128@2x.png")
    for size in [30, 44, 71, 89, 107, 142, 150, 284, 310]:
        base.resize((size, size), Image.Resampling.LANCZOS).save(ICON_DIR / f"Square{size}x{size}Logo.png")
    base.resize((50, 50), Image.Resampling.LANCZOS).save(ICON_DIR / "StoreLogo.png")
    base.save(ICON_DIR / "icon.ico", format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (256, 256)])


def remove_corner_background(src: Image.Image) -> Image.Image:
    img = src.convert("RGBA")
    pix = img.load()
    w, h = img.size
    seeds = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
    seed_colors = [pix[x, y][:3] for x, y in seeds]
    seen = set(seeds)
    queue = deque(seeds)

    def close_to_seed(rgb):
        return any(sum(abs(rgb[i] - c[i]) for i in range(3)) < 55 for c in seed_colors)

    while queue:
        x, y = queue.popleft()
        r, g, b, a = pix[x, y]
        if a and close_to_seed((r, g, b)):
            pix[x, y] = (r, g, b, 0)
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in seen:
                    seen.add((nx, ny))
                    queue.append((nx, ny))
    return img


def ui_asset(name: str) -> Image.Image:
    return remove_corner_background(Image.open(SOURCE / name))


def paste_ui(base: Image.Image, asset: Image.Image, center_x: int, top: int, max_width: int, shadow=True):
    scale = min(1.0, max_width / asset.width)
    size = (round(asset.width * scale), round(asset.height * scale))
    img = asset.resize(size, Image.Resampling.LANCZOS)
    x = round(center_x - size[0] / 2)
    if shadow:
        alpha = img.getchannel("A")
        shadow_img = Image.new("RGBA", size, (0, 0, 0, 210))
        shadow_img.putalpha(alpha.filter(ImageFilter.GaussianBlur(22)))
        base.alpha_composite(shadow_img, (x, top + 26))
    base.alpha_composite(img, (x, top))


def title(draw, main: str, sub: str):
    draw_fit(draw, (72, 80), main, 930, 64, TEXT, True)
    draw_wrapped(draw, (76, 170), sub, 900, 30, MUTED)


def poster_cover():
    img = canvas()
    d = ImageDraw.Draw(img)
    draw_fit(d, (72, 76), "Windows 上的", 900, 48, BLUE, True)
    draw_fit(d, (72, 145), "Claude 审批灵动岛", 930, 74, TEXT, True)
    draw_wrapped(d, (76, 255), "看状态、抓审批、少盯终端。公开版聚焦 Claude Code 直接审批，Kimi / Codex 做监控提醒。", 900, 30, MUTED)
    paste_ui(img, ui_asset("approval-single.png"), 540, 430, 930)
    card(d, (110, 765, 970, 900), "真实界面", "实际运行截图。Claude 审批来了，岛上直接处理。", BLUE)
    card(d, (110, 940, 970, 1075), "少翻终端", "Claude Code 等待审批时，悬浮岛会把关键操作放到桌面前台。", CYAN)
    card(d, (110, 1115, 970, 1250), "关闭不阻断", "Agent Island 不在线时回退原生审批，不再自动拒绝。", ORANGE)
    draw_wrapped(d, (112, 1310), "适合 Windows 上同时跑多个 coding agent 的本地工作流。", 850, 25, BLUE, True)
    img.save(MARKETING / "01-cover-windows-agent-island.png")


def poster_capabilities():
    img = canvas()
    d = ImageDraw.Draw(img)
    title(d, "公开版真实能做什么", "清楚区分：Claude 直接审批；Kimi / Codex 监控提醒，不接管。")
    paste_ui(img, ui_asset("overview-three-agents.png"), 540, 300, 930)
    card(d, (110, 855, 970, 975), "Claude Code 2.1.131", "审批提醒、Allow / Deny、部分 Session 授权已实测。", ORANGE)
    card(d, (110, 1005, 970, 1125), "Kimi CLI 1.35.0", "状态监控与审批提醒；审批仍回到 Kimi 窗口处理。", CYAN)
    card(d, (110, 1155, 970, 1275), "Codex CLI 0.128.0", "状态观察与 approval-like 提醒；暂不直接审批。", PURPLE)
    draw_wrapped(d, (112, 1330), "agent 更新后，hook schema、审批协议或日志格式变化，都可能导致识别失效。", 850, 24, (255, 218, 165), True)
    img.save(MARKETING / "02-real-capabilities.png")
    img.save(MARKETING / "02-states-and-approvals.png")


def poster_approvals():
    img = canvas()
    d = ImageDraw.Draw(img)
    title(d, "为什么只接 Claude", "不是做不到更多，而是公开版选择更稳、更少侵入的边界。")
    paste_ui(img, ui_asset("approval-single.png"), 540, 320, 930)
    card(d, (110, 720, 970, 870), "Claude：直接审批", "基于公开 hook 流程，岛上可处理 Allow / Deny。", ORANGE)
    card(d, (110, 910, 970, 1080), "Kimi：只提醒", "私有实验可接管，但需要 Python shim 和运行时 patch，公开版不放。", CYAN)
    card(d, (110, 1120, 970, 1290), "Codex：只观察", "没有稳定公开审批 API；Codex Desktop 也已有自己的审批弹窗。", PURPLE)
    img.save(MARKETING / "03-local-hooks-privacy.png")
    img.save(MARKETING / "03-local-privacy-architecture.png")


def poster_limits():
    img = canvas()
    d = ImageDraw.Draw(img)
    title(d, "本地 hook，风险说清", "默认不上传项目内容；但安装/修复会改本地 agent 配置，所以必须可检查、可还原。")
    paste_ui(img, ui_asset("overview-heavy.png"), 540, 275, 900)
    card(d, (110, 775, 970, 910), "本地链路", "Agent CLI -> hook -> bridge -> island UI。默认无云端 relay。", BLUE)
    card(d, (110, 940, 970, 1075), "会改配置", "写入 Claude / Codex / Kimi hook，并部署本地 bridge。", ORANGE)
    card(d, (110, 1105, 970, 1240), "可还原", "Settings 和卸载器提供 Restore，可清理托管 hooks。", CYAN)
    draw_wrapped(d, (112, 1302), "测试：Claude 2.1.131 / Kimi 1.35.0 / Codex 0.128.0。Kimi / Codex 审批不接管。", 850, 24, (255, 218, 165), True)
    draw_wrapped(d, (112, 1374), "GitHub: Doubixilin/agent-island-windows", 850, 23, BLUE, True)
    img.save(MARKETING / "04-open-source-limits.png")
    img.save(MARKETING / "04-open-source-github.png")


def main():
    MARKETING.mkdir(parents=True, exist_ok=True)
    save_app_icon()
    poster_cover()
    poster_capabilities()
    poster_approvals()
    poster_limits()
    print("Generated Agent Island icons and real-UI Xiaohongshu posters.")


if __name__ == "__main__":
    main()
