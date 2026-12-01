from csman import assets


def test_default_logo_exists():
    assert assets.DEFAULT_LOGO in assets.list_logos()


def test_list_logos_all_have_files():
    names = assets.list_logos()
    assert names
    for name in names:
        assert (assets.logo_dir() / f"{name}.png").is_file()


def test_resolve_logo_falls_back_to_default():
    assert assets.resolve_logo(assets.DEFAULT_LOGO) == assets.logo_dir() / f"{assets.DEFAULT_LOGO}.png"
    assert assets.resolve_logo("不存在的猫") == assets.resolve_logo(assets.DEFAULT_LOGO)
    assert assets.resolve_logo(None) == assets.resolve_logo(assets.DEFAULT_LOGO)


def test_build_ico(tmp_path):
    dest = tmp_path / "logo.ico"
    assert assets.build_ico(dest, "黑猫") == dest
    assert dest.is_file()
    assert dest.stat().st_size > 0
