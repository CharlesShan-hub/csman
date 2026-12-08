"""GitHub 风格的品牌横幅：渐变底 + 图标 + 名称 / 版本 / 一句话介绍。

同一个组件被「空状态」和设置里的「介绍」页共用，保证品牌视觉一致。
渐变、文字和版本徽章都预渲染进图片（CustomTkinter 的 Frame/Label 无法真透明，
叠控件会把渐变盖住），只有可切换的 logo 用控件承载。
"""

from __future__ import annotations

import os

import customtkinter as ctk
from PIL import Image, ImageDraw, ImageFont

from .. import __version__
from ..assets import resolve_logo

# 每套主题一套横幅配色：深色走深底浅字，浅色走浅底深字
_BANNERS = {
    "玄青": {
        "top": (27, 36, 56), "bottom": (58, 45, 92),
        "glow_a": (122, 142, 255, 44), "glow_b": (88, 196, 216, 30),
        "text": (244, 247, 251), "sub": (196, 207, 225),
        "pill": (44, 58, 87), "pill_text": (220, 229, 245),
        "chip": "#F7F9FC", "border": (255, 255, 255, 40),
    },
    "黛绿": {
        "top": (2, 19, 20), "bottom": (18, 56, 41),
        "glow_a": (181, 255, 88, 34), "glow_b": (47, 157, 120, 28),
        "text": (233, 244, 236), "sub": (164, 190, 178),
        "pill": (23, 52, 40), "pill_text": (190, 230, 182),
        "chip": "#F4FBF2", "border": (181, 255, 88, 30),
    },
    "竹青": {
        "top": (228, 233, 247), "bottom": (201, 211, 234),
        "glow_a": (176, 176, 213, 55), "glow_b": (60, 125, 92, 26),
        "text": (34, 49, 77), "sub": (91, 108, 140),
        "pill": (214, 223, 242), "pill_text": (47, 122, 88),
        "chip": "#F2F5FC", "border": (60, 125, 92, 30),
    },
    "米白": {
        "top": (247, 241, 231), "bottom": (233, 217, 195),
        "glow_a": (176, 106, 47, 24), "glow_b": (169, 119, 42, 18),
        "text": (58, 50, 42), "sub": (111, 98, 82),
        "pill": (239, 223, 201), "pill_text": (150, 88, 34),
        "chip": "#F9F5EC", "border": (176, 106, 47, 26),
    },
}


def _banner_palette() -> dict:
    from .theme import THEME

    return _BANNERS.get(THEME, _BANNERS["玄青"])

# 优先用同时覆盖中英文的字体；标题用同族粗体
_FONT_PAIRS = (
    ("C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/msyh.ttc"),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
     "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
     "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
)


def _font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for bold_path, regular_path in _FONT_PAIRS:
        path = bold_path if bold else regular_path
        if os.path.exists(path):
            try:
                return ImageFont.truetype(path, size)
            except Exception:
                continue
    return ImageFont.load_default()


def _banner_image(width: int, height: int, radius: int) -> Image.Image:
    """按当前主题生成带圆角、柔光斑、标题与版本徽章的渐变背景（2 倍图更清晰）。"""
    s = 2
    w, h = max(width, 2) * s, max(height, 2) * s
    p = _banner_palette()
    top, bottom = p["top"], p["bottom"]

    # 先画 1px 宽的竖向渐变，再横向拉伸，避免逐像素大循环
    grad = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(h - 1, 1)
        grad.putpixel(
            (0, y),
            tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)),
        )
    img = grad.resize((w, h)).convert("RGBA")

    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((w * 0.62, -h * 0.9, w * 1.05, h * 0.9), fill=p["glow_a"])
    gd.ellipse((-w * 0.18, h * 0.35, w * 0.38, h * 1.6), fill=p["glow_b"])
    img = Image.alpha_composite(img, glow)

    draw = ImageDraw.Draw(img)
    draw.text(
        (128 * s, 56 * s), "csman", font=_font(24 * s, True),
        fill=p["text"], anchor="lm",
    )
    draw.text(
        (128 * s, 90 * s), "项目资源管理器 · 脚本 / 连接 / 密码，一处管好",
        font=_font(12 * s), fill=p["sub"], anchor="lm",
    )

    # 右上角版本徽章
    pill_font = _font(11 * s)
    text = f"v{__version__}"
    pill_w = draw.textlength(text, font=pill_font) + 16 * s
    pill_h = 20 * s
    x2, y1 = w - 22 * s, 40 * s
    draw.rounded_rectangle(
        (x2 - pill_w, y1, x2, y1 + pill_h), radius=8 * s, fill=p["pill"]
    )
    draw.text(
        (x2 - pill_w / 2, y1 + pill_h / 2), text,
        font=pill_font, fill=p["pill_text"], anchor="mm",
    )

    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, w - 1, h - 1), radius=radius * s, fill=255
    )
    img.putalpha(mask)

    border = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle(
        (0, 0, w - 1, h - 1),
        radius=radius * s,
        outline=p["border"],
        width=s,
    )
    return Image.alpha_composite(img, border)


class Banner(ctk.CTkFrame):
    """品牌横幅。宽度可固定，也可用 pack(fill="x") 跟随父容器。"""

    def __init__(
        self,
        master,
        width: int = 520,
        height: int = 148,
        radius: int = 14,
    ):
        super().__init__(master, fg_color="transparent", width=width, height=height)
        self.pack_propagate(False)  # 固定高度，不被内容撑开
        self._h = height
        self._r = radius
        self._cur_width = 0
        self._job: str | None = None

        self._bg_label = ctk.CTkLabel(self, text="")
        self._bg_label.place(x=0, y=0)

        # 图标放在浅色圆角底板上，渐变上更稳
        chip = ctk.CTkFrame(
            self, width=88, height=88, corner_radius=14,
            fg_color=_banner_palette()["chip"],
        )
        chip.place(x=22, rely=0.5, anchor="w")
        self._logo_label = ctk.CTkLabel(chip, text="")
        self._logo_label.place(relx=0.5, rely=0.5, anchor="center")
        self._logo_image = None
        self.set_logo()

        self.bind("<Configure>", self._on_configure)

    def set_logo(self, name: str | None = None) -> None:
        """换横幅里的图标；name 为空时读当前配置。"""
        path = resolve_logo(name)
        if path is None:
            return
        try:
            img = Image.open(path).convert("RGBA")
            self._logo_image = ctk.CTkImage(
                light_image=img, dark_image=img, size=(64, 64)
            )
            self._logo_label.configure(image=self._logo_image)
        except Exception:
            pass

    def _on_configure(self, event) -> None:
        if event.width <= 1 or abs(event.width - self._cur_width) < 2:
            return
        self._cur_width = event.width
        if self._job is not None:
            self.after_cancel(self._job)
        self._job = self.after(90, self._render_bg)  # 拖动窗口时防抖

    def _render_bg(self) -> None:
        self._job = None
        w = self._cur_width
        if w <= 1:
            return
        img = _banner_image(w, self._h, self._r)
        self._bg_image = ctk.CTkImage(
            light_image=img, dark_image=img, size=(w, self._h)
        )
        # CTk 控件不会跟随外部 place 拉伸，必须同步设置自身尺寸，内部 canvas 才会铺满
        self._bg_label.configure(image=self._bg_image, width=w, height=self._h)
