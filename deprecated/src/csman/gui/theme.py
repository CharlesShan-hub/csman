"""GUI 统一视觉：按当前主题导出颜色常量、尺寸与外部链接。

主题在进程启动时确定（appearance / theme 来自 config.yaml），
切换主题由设置页保存后自动重启 GUI，所以这里的常量可以保持简单。
"""

from __future__ import annotations

from ..config import load_config
from ..themes import THEMES, resolve_theme

GITHUB_URL = "https://github.com/CharlesShan-hub/csman"
# GUI 图标素材来源（iconfont 猫猫合集）
ICON_URL = (
    "https://www.iconfont.cn/collections/detail"
    "?spm=a313x.user_detail.i1.dc64b3430.4f813a815amtmt&cid=53057"
)

try:
    _cfg = load_config()
except Exception:
    _cfg = {}

APPEARANCE, THEME = resolve_theme(_cfg)
_P = THEMES[THEME]

# 背景与容器
BG = _P["bg"]
SIDEBAR = _P["sidebar"]
CARD = _P["card"]
CARD_HOVER = _P["card_hover"]
BORDER = _P["border"]

# 文字
TEXT = _P["text"]
MUTED = _P["muted"]

# 强调与状态
ACCENT = _P["accent"]
ACCENT_HOVER = _P["accent_hover"]
# 强调色很亮时（如黛绿的柠檬绿），填充控件上的文字要用深色才看得清
ON_ACCENT = _P.get("on_accent", "#ffffff")
# 需要白字的实心控件（分段按钮）用更深一档的强调色
ACCENT_DEEP = _P.get("accent_deep", ACCENT)
# 添加入口（详情页右上角「＋」）：绿色描边样式，与红色删除按钮同一套表达
ADD = _P["success"]
ADD_SOFT = _P["success_soft"]
SELECTED = _P["selected"]
DANGER = _P["danger"]
DANGER_HOVER = _P["danger_hover"]
DANGER_SOFT = _P["danger_soft"]
WARN = _P["warn"]

SIDEBAR_WIDTH = 300
CARD_RADIUS = 12
