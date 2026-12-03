"""界面图标：读取随 assets 打包的 Lucide PNG，并按当前主题色着色。

Tk 不能直接显示 SVG，所以 tools/fetch_icons.py 会先把 SVG 渲染成白色 PNG；
运行时这里只保留白色图形的透明度，再填充成任意主题色，并按 (名字, 颜色, 尺寸) 缓存。
"""

from __future__ import annotations

from functools import lru_cache

import customtkinter as ctk
from PIL import Image, ImageDraw

from ..assets import asset_file


@lru_cache(maxsize=64)
def _glyph(name: str) -> Image.Image | None:
    path = asset_file(f"icons/png/{name}.png")
    if not path.is_file():
        return None
    with Image.open(path) as im:
        return im.convert("RGBA")


@lru_cache(maxsize=256)
def icon(name: str, color: str, size: int = 16) -> ctk.CTkImage | None:
    """按名字取着色后的图标；资源缺失时返回 None（控件按无图处理）。"""
    base = _glyph(name)
    if base is None:
        return None
    img = Image.new("RGBA", base.size, color)
    img.putalpha(base.getchannel("A"))
    return ctk.CTkImage(light_image=img, dark_image=img, size=(size, size))


@lru_cache(maxsize=8)
def dot(color: str, size: int = 8) -> ctk.CTkImage:
    """实心圆点：状态栏这类小指示器，图标库里的 circle 是空心的，不合适。"""
    scale = 4
    px = size * scale
    img = Image.new("RGBA", (px, px), (0, 0, 0, 0))
    ImageDraw.Draw(img).ellipse((0, 0, px - 1, px - 1), fill=color)
    return ctk.CTkImage(light_image=img, dark_image=img, size=(size, size))
