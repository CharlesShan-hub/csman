"""界面图标：读取随 assets 打包的 Lucide PNG，并按当前主题色着色。

Tk 不能直接显示 SVG，所以 tools/fetch_icons.py 会先把 SVG 渲染成白色 PNG；
运行时这里只保留白色图形的透明度，再填充成任意主题色，并按 (名字, 颜色, 尺寸) 缓存。
"""

from __future__ import annotations

from functools import lru_cache

import customtkinter as ctk
from PIL import Image, ImageDraw

from ..assets import asset_file
from .banner import _font

# 头像底色：挑一组低饱和颜色，深浅色主题下都不刺眼，也方便靠颜色区分项目
_AVATAR_COLORS = (
    "#5B8DEF",
    "#8B7BF0",
    "#4FAE9E",
    "#E0915A",
    "#C9739B",
    "#67A06B",
)


@lru_cache(maxsize=64)
def _glyph(name: str) -> Image.Image | None:
    path = asset_file(f"icons/png/{name}.png")
    if not path.is_file():
        return None
    with Image.open(path) as im:
        return im.convert("RGBA")


@lru_cache(maxsize=256)
def icon(name: str, color: str, size: int = 16, rotate: int = 0) -> ctk.CTkImage | None:
    """按名字取着色后的图标；资源缺失时返回 None（控件按无图处理）。

    rotate 用于复用现有图标（如 chevron-down 旋转 180° 当上箭头）。
    """
    base = _glyph(name)
    if base is None:
        return None
    img = Image.new("RGBA", base.size, color)
    img.putalpha(base.getchannel("A"))
    if rotate:
        img = img.rotate(rotate, expand=False)
    return ctk.CTkImage(light_image=img, dark_image=img, size=(size, size))


@lru_cache(maxsize=8)
def dot(color: str, size: int = 8) -> ctk.CTkImage:
    """实心圆点：状态栏这类小指示器，图标库里的 circle 是空心的，不合适。"""
    scale = 4
    px = size * scale
    img = Image.new("RGBA", (px, px), (0, 0, 0, 0))
    ImageDraw.Draw(img).ellipse((0, 0, px - 1, px - 1), fill=color)
    return ctk.CTkImage(light_image=img, dark_image=img, size=(size, size))


# 头像预设色：莫兰迪偏灰、马卡龙偏浅、鲜明饱和；浅色自动配深色字形
AVATAR_PALETTES = {
    "莫兰迪": [
        "#8D99AE", "#9C8AA5", "#B5A8A8", "#A9B4A0",
        "#C2B8A3", "#A7A2A0", "#7D8CA3", "#8F8073",
    ],
    "马卡龙": [
        "#F4A7B9", "#F7C59F", "#F9E79F", "#A8E6CF",
        "#AEE1F9", "#C7CEEA", "#E2B6CF", "#B8E0D2",
    ],
    "鲜明": [
        "#5B8DEF", "#8B7BF0", "#4FAE9E", "#E0915A",
        "#C9739B", "#67A06B", "#E05C5C", "#3D8BD4",
    ],
}


def avatar_color(name: str) -> str:
    """没指定颜色时，按项目名稳定地取一个底色。"""
    return _AVATAR_COLORS[sum(map(ord, name)) % len(_AVATAR_COLORS)]


def _readable_on(color: str) -> str:
    """浅色底用深字，深色底用白字。"""
    value = color.lstrip("#")
    try:
        r, g, b = (int(value[i:i + 2], 16) for i in (0, 2, 4))
    except (ValueError, IndexError):
        return "#ffffff"
    luminance = 0.299 * r + 0.587 * g + 0.114 * b
    return "#2B2B2B" if luminance > 165 else "#ffffff"


def normalize_color(color: str) -> str:
    """兼容 GPUI 写入的无 # 六位十六进制（如 b5a8a8）：补上 # 让 Tk / PIL 认识。

    其它值（颜色名、带 # 的 hex、空值）原样返回，交给调用方的回退逻辑。
    """
    c = (color or "").strip()
    if len(c) == 6 and not c.startswith("#"):
        try:
            int(c, 16)
        except ValueError:
            return c
        return "#" + c
    return c


def avatar(
    name: str, icon_name: str = "", size: int = 22, color: str = ""
) -> ctk.CTkImage:
    """项目头像：彩色圆角方块 + 图标；没有图标时用首字母。"""
    text = (name.strip() or "?")[0].upper()
    bg = normalize_color(color) or avatar_color(name)
    ink = _readable_on(bg)
    s = 2  # 2 倍图，高分屏下不糊
    px = size * s
    img = Image.new("RGBA", (px, px), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    draw.rounded_rectangle((0, 0, px - 1, px - 1), radius=7 * s, fill=bg)

    glyph = _glyph(icon_name) if icon_name else None
    if glyph is not None:
        gsize = max(8, round(px * 0.56))
        glyph = glyph.resize((gsize, gsize), Image.LANCZOS)
        # 原始图标是白色的，按前景色重新着色，浅色底也能看清
        tinted = Image.new("RGBA", glyph.size, ink)
        tinted.putalpha(glyph.getchannel("A"))
        img.alpha_composite(tinted, ((px - gsize) // 2, (px - gsize) // 2))
    else:
        draw.text(
            (px / 2, px / 2 - 1), text, font=_font(11 * s, True),
            fill=ink, anchor="mm",
        )
    return ctk.CTkImage(light_image=img, dark_image=img, size=(size, size))
