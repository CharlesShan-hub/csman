"""主题色板与外观解析的单元测试。"""

from csman import themes

PALETTE_KEYS = {
    "bg", "sidebar", "card", "card_hover", "border", "text", "muted",
    "accent", "accent_hover", "selected", "danger", "danger_hover",
    "danger_soft", "warn",
}


def test_themes_are_complete():
    assert len(themes.THEMES) == 4
    for name, palette in themes.THEMES.items():
        assert palette["mode"] in ("dark", "light"), name
        assert PALETTE_KEYS <= palette.keys(), name


def test_default_and_explicit_theme():
    assert themes.resolve_theme({}) == ("dark", "深海")
    assert themes.resolve_theme({"appearance": "light"}) == ("light", "晴空")
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "米白"}
    ) == ("light", "米白")
    assert themes.resolve_theme(
        {"appearance": "dark", "theme": "暖夜"}
    ) == ("dark", "暖夜")


def test_invalid_or_mismatched_theme_falls_back():
    assert themes.resolve_theme({"theme": "dark"}) == ("dark", "深海")
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "深海"}
    ) == ("light", "晴空")
    assert themes.resolve_theme({"appearance": "紫色"}) == ("dark", "深海")


def test_system_mode(monkeypatch):
    monkeypatch.setattr(themes, "system_mode", lambda: "light")
    assert themes.resolve_theme(
        {"appearance": "system", "theme": "米白"}
    ) == ("system", "米白")
    assert themes.resolve_theme(
        {"appearance": "system", "theme": "深海"}
    ) == ("system", "晴空")
