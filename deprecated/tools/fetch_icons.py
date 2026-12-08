"""从 Iconify 下载 Lucide 图标，渲染成 GUI 用的 PNG。

只在新增 / 替换图标时手动运行，不是运行时依赖：

    python -m pip install resvg-py
    python tools/fetch_icons.py

输出（都会随 assets 一起打包）：
    assets/icons/svg/<名字>.svg   白色描边的原始 SVG，保留来源便于以后重绘
    assets/icons/png/<名字>.png   96px 白色透明 PNG，运行时按主题色着色

图标库：Lucide（ISC），详见 assets/icons/LICENSE。
"""

from __future__ import annotations

import sys
import time
import urllib.request
from pathlib import Path

# 侧栏 / 详情 / 弹窗实际用到的图标；新增图标时在这里加名字
ICONS = [
    "settings",
    "refresh-cw",
    "stethoscope",
    "search",
    "folder",
    "folder-open",
    "plus",
    "x",
    "pencil",
    "arrow-up-right",
    "check",
    "triangle-alert",
    "info",
    "eye",
    "eye-off",
    "play",
    "code",
    "chevron-right",
    "chevron-down",
    "ellipsis",
    "terminal",
    "server",
    "database",
    "route",
    "link",
    "key",
    "monitor",
]

SIZE = 96
API = "https://api.iconify.design/lucide/{name}.svg?color=white"
ROOT = Path(__file__).resolve().parents[1]
# 项目图标集和界面图标放在同一目录，避免两处维护名单
sys.path.insert(0, str(ROOT / "src"))
from csman.assets import PROJECT_ICONS  # noqa: E402

ICONS = list(dict.fromkeys([*ICONS, *PROJECT_ICONS]))
SVG_DIR = ROOT / "assets" / "icons" / "svg"
PNG_DIR = ROOT / "assets" / "icons" / "png"


def main() -> None:
    try:
        import resvg_py
    except ImportError:
        raise SystemExit("缺少渲染工具，先执行：python -m pip install resvg-py")

    SVG_DIR.mkdir(parents=True, exist_ok=True)
    PNG_DIR.mkdir(parents=True, exist_ok=True)
    for name in ICONS:
        request = urllib.request.Request(
            API.format(name=name), headers={"User-Agent": "Mozilla/5.0"}
        )
        for attempt in range(3):  # 网络偶发断连，重试几次
            try:
                with urllib.request.urlopen(request, timeout=20) as response:
                    svg = response.read().decode("utf-8")
                break
            except Exception:
                if attempt == 2:
                    raise
                time.sleep(1.5)
        (SVG_DIR / f"{name}.svg").write_text(svg, encoding="utf-8")
        png = resvg_py.svg_to_bytes(svg_string=svg, width=SIZE, height=SIZE)
        (PNG_DIR / f"{name}.png").write_bytes(bytes(png))
        print(f"ok {name}")


if __name__ == "__main__":
    sys.exit(main())
