"""GUI 图标资源：定位目录、列出全部图标、按名字解析。

源码运行时读项目根的 assets/logos/png；PyInstaller 打包后读解包目录
（build.ps1 用 --add-data "assets;assets" 把整套图片打进去）。
"""

from __future__ import annotations

import sys
from pathlib import Path

DEFAULT_LOGO = "牛奶猫"


def asset_file(name: str) -> Path:
    """assets 目录下的文件路径（源码 / 打包两种布局）。"""
    if getattr(sys, "frozen", False):
        base = Path(getattr(sys, "_MEIPASS", Path(sys.executable).parent))
    else:
        base = Path(__file__).resolve().parents[2]
    return base / "assets" / name


def logo_dir() -> Path:
    """PNG 图标所在目录。"""
    return asset_file("logos/png")


def list_logos() -> list[str]:
    """全部可选图标名（按名字排序）；目录不存在时返回空列表。"""
    directory = logo_dir()
    if not directory.is_dir():
        return []
    return sorted((p.stem for p in directory.glob("*.png")), key=str.casefold)


def resolve_logo(name: str | None) -> Path | None:
    """把配置里的名字解析成 PNG 路径；名字无效时回退默认图标，再回退第一个。"""
    directory = logo_dir()
    names = list_logos()
    if not names:
        return None
    picked = name if name in names else (DEFAULT_LOGO if DEFAULT_LOGO in names else names[0])
    return directory / f"{picked}.png"


def build_ico(dest: Path, name: str | None = None) -> Path | None:
    """把选中图标合成多尺寸 .ico（打包 exe 用）；找不到图片时返回 None。"""
    from PIL import Image

    source = resolve_logo(name)
    if source is None:
        return None
    dest = Path(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    with Image.open(source) as im:
        im.convert("RGBA").save(dest, format="ICO", sizes=sizes)
    return dest


def _main() -> None:
    """供 build.ps1 调用：用当前配置里的图标生成 exe 图标。"""
    import argparse

    from .config import load_config

    parser = argparse.ArgumentParser(description="生成打包用的 exe 图标")
    parser.add_argument("--ico", required=True, help="输出 .ico 路径")
    args = parser.parse_args()
    path = build_ico(Path(args.ico), load_config().get("logo"))
    if path is None:
        raise SystemExit("没有找到图标资源（assets/logos/png）")
    print(path)


if __name__ == "__main__":
    _main()
