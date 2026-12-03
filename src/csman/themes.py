"""界面主题：深浅色模式与四套配色（GUI 和 CLI 共用）。

GUI 启动时按 ~/.csman/config.yaml 里的 appearance / theme 选一套色板；
切换主题由 GUI 保存配置后自动重启进程，保证所有窗口都用上新颜色。
"""

from __future__ import annotations

APPEARANCES = {"dark": "深色", "light": "浅色", "system": "跟随系统"}

# 色板键与 gui/theme.py 导出的常量一一对应
THEMES: dict[str, dict] = {
    "深海": {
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
        "warn": "#e5c07b",
    },
    "暖夜": {
        "mode": "dark",
        "bg": "#171310",
        "sidebar": "#1e1915",
        "card": "#26201a",
        "card_hover": "#302820",
        "border": "#3a3027",
        "text": "#f0e6da",
        "muted": "#a39585",
        "accent": "#e0915a",
        "accent_hover": "#f0a772",
        "selected": "#3d2c20",
        "danger": "#e57373",
        "danger_hover": "#f28b8b",
        "danger_soft": "#3a2222",
        "warn": "#e5c07b",
    },
    "晴空": {
        "mode": "light",
        "bg": "#e7f0fd",
        "sidebar": "#d9e6fa",
        "card": "#f8fbff",
        "card_hover": "#e1edfd",
        "border": "#bfd4f2",
        "text": "#17233a",
        "muted": "#50628a",
        "accent": "#2563eb",
        "accent_hover": "#3b7bf5",
        "selected": "#c9ddfb",
        "danger": "#c93a3a",
        "danger_hover": "#dd5252",
        "danger_soft": "#fbe0e0",
        "warn": "#a86a12",
    },
    "米白": {
        "mode": "light",
        "bg": "#f8f5ef",
        "sidebar": "#efe9df",
        "card": "#fffdf9",
        "card_hover": "#f3ecdf",
        "border": "#e0d6c6",
        "text": "#3a322a",
        "muted": "#8a7c6c",
        "accent": "#c07a3e",
        "accent_hover": "#d5904f",
        "selected": "#f1e2cf",
        "danger": "#c0504d",
        "danger_hover": "#d46663",
        "danger_soft": "#f7e2df",
        "warn": "#a9772a",
    },
}

DEFAULT_THEMES = {"dark": "深海", "light": "晴空"}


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
    theme = THEMES.get(name)
    if theme is None or theme["mode"] != mode:
        name = DEFAULT_THEMES[mode]
    return appearance, name
