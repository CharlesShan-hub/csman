"""界面主题：深浅色模式与四套配色（GUI 和 CLI 共用）。

GUI 启动时按 ~/.csman/config.yaml 里的 appearance / theme 选一套色板；
切换主题由 GUI 保存配置后自动重启进程，保证所有窗口都用上新颜色。
"""

from __future__ import annotations

APPEARANCES = {"dark": "深色", "light": "浅色", "system": "跟随系统"}

# 色板键与 gui/theme.py 导出的常量一一对应
THEMES: dict[str, dict] = {
    "玄青": {
        "mode": "dark",
        "bg": "#0f1115",
        "sidebar": "#151922",
        "card": "#1b202b",
        "card_hover": "#232936",
        "border": "#2a3140",
        "text": "#e6e9ef",
        "muted": "#8b93a1",
        "accent": "#4c8dff",
        "accent_hover": "#6aa1ff",
        "selected": "#22304a",
        "danger": "#e06c75",
        "danger_hover": "#f07f88",
        "danger_soft": "#3a2024",
        "success": "#7cc08a",
        "success_soft": "#22352a",
        "warn": "#e5c07b",
    },
    "黛绿": {
        "mode": "dark",
        "bg": "#011314",
        "sidebar": "#06191a",
        "card": "#12282a",
        "card_hover": "#1a3436",
        "border": "#22403c",
        "text": "#e9f4ec",
        "muted": "#8fa79c",
        "accent": "#b5ff58",
        "accent_hover": "#c8ff7d",
        # 用白字填充的控件（分段按钮）改用更深一档的绿，保证对比度
        "accent_deep": "#2f7d4f",
        "selected": "#1e3a2e",
        "danger": "#ff6b6b",
        "danger_hover": "#ff8585",
        "danger_soft": "#3a1f22",
        "success": "#8fe0a8",
        "success_soft": "#1f3a2c",
        "on_accent": "#06191a",
        "warn": "#e8c35a",
    },
    "竹青": {
        "mode": "light",
        "bg": "#cbd6ee",
        "sidebar": "#c2cfeb",
        "card": "#d9e3f6",
        "card_hover": "#d1ddf2",
        "border": "#bac9e6",
        "text": "#22314d",
        "muted": "#54678a",
        "accent": "#2b7252",
        "accent_hover": "#3a8a64",
        "selected": "#b9cae7",
        "danger": "#c94436",
        "danger_hover": "#da5a4c",
        "danger_soft": "#f6dcd9",
        "success": "#2f8b57",
        "success_soft": "#d9ebe1",
        "warn": "#95700f",
    },
    "米白": {
        "mode": "light",
        "bg": "#ece4d6",
        "sidebar": "#e3dac9",
        "card": "#f6f1e7",
        "card_hover": "#efe7d8",
        "border": "#d7cbb7",
        "text": "#3a322a",
        "muted": "#7d6c55",
        "accent": "#b06a2f",
        "accent_hover": "#c47c3e",
        "selected": "#e8d7bf",
        "danger": "#bf4a47",
        "danger_hover": "#d46663",
        "danger_soft": "#f7e2df",
        "success": "#5f7d3f",
        "success_soft": "#e9eedd",
        "warn": "#a9772a",
    },
}

DEFAULT_THEMES = {"dark": "玄青", "light": "竹青"}
# 旧主题名兼容：深海改名玄青、暖夜 / 墨绿统一为黛绿、晴空改名竹青
THEME_ALIASES = {"深海": "玄青", "暖夜": "黛绿", "墨绿": "黛绿", "晴空": "竹青"}


def system_mode() -> str:
    """当前系统外观：light / dark（读不到时按深色）。"""
    try:
        import darkdetect

        return "light" if darkdetect.isLight() else "dark"
    except Exception:
        return "dark"


def resolve_theme(cfg: dict | None = None) -> tuple[str, str]:
    """返回 (appearance, 实际生效的主题名)。

    appearance 缺失或无效时按 dark；跟随系统时按当前系统深浅色选主题；
    主题名无效、或与模式不匹配时，回退到该模式的默认主题。
    """
    cfg = cfg or {}
    appearance = str(cfg.get("appearance") or "dark").lower()
    if appearance not in APPEARANCES:
        appearance = "dark"
    mode = system_mode() if appearance == "system" else appearance
    name = str(cfg.get("theme") or "")
    name = THEME_ALIASES.get(name, name)
    theme = THEMES.get(name)
    if theme is None or theme["mode"] != mode:
        name = DEFAULT_THEMES[mode]
    return appearance, name
