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
    assert themes.resolve_theme({}) == ("dark", "玄青")
    assert themes.resolve_theme({"appearance": "light"}) == ("light", "竹青")
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "米白"}
    ) == ("light", "米白")
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "竹青"}
    ) == ("light", "竹青")
    # 旧主题名继续可用：晴空映射到竹青
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "晴空"}
    ) == ("light", "竹青")
    assert themes.resolve_theme(
        {"appearance": "dark", "theme": "黛绿"}
    ) == ("dark", "黛绿")
    # 旧主题名继续可用：暖夜 / 墨绿都映射到黛绿
    assert themes.resolve_theme(
        {"appearance": "dark", "theme": "暖夜"}
    ) == ("dark", "黛绿")
    assert themes.resolve_theme(
        {"appearance": "dark", "theme": "墨绿"}
    ) == ("dark", "黛绿")
    # 深海已改名为玄青，旧配置照样识别
    assert themes.resolve_theme(
        {"appearance": "dark", "theme": "深海"}
    ) == ("dark", "玄青")


def test_invalid_or_mismatched_theme_falls_back():
    assert themes.resolve_theme({"theme": "dark"}) == ("dark", "玄青")
    assert themes.resolve_theme(
        {"appearance": "light", "theme": "玄青"}
    ) == ("light", "竹青")
    assert themes.resolve_theme({"appearance": "紫色"}) == ("dark", "玄青")


def test_system_mode(monkeypatch):
    monkeypatch.setattr(themes, "system_mode", lambda: "light")
    assert themes.resolve_theme(
        {"appearance": "system", "theme": "米白"}
    ) == ("system", "米白")
    assert themes.resolve_theme(
        {"appearance": "system", "theme": "玄青"}
    ) == ("system", "竹青")
