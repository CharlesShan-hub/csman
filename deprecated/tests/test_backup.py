import json
from pathlib import Path

import pytest

from csman import backup


@pytest.fixture
def fake_config(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    cfg = tmp_path / "cfg"
    cfg.mkdir()
    (cfg / "projects.yaml").write_text("projects: []\n", encoding="utf-8")
    monkeypatch.setattr(backup, "CONFIG_DIR", cfg)
    monkeypatch.setattr(
        backup, "_collect_passwords",
        lambda: {"projects": {"demo": {"db:主库": "S3cret-数据库密码"}}, "connections": {"小院": "conn"}},
    )
    return cfg


def test_backup_roundtrip(fake_config: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    dest = tmp_path / "b.csmanbak"
    info = backup.create_backup(dest, "password123", hint="生日")

    assert dest.is_file()
    assert info["files"] == ["projects.yaml"]
    assert info["project_passwords"] == 1
    assert info["connection_passwords"] == 1
    assert backup.read_info(dest)["hint"] == "生日"

    # 提示是明文，但内容（含密码）在加密载荷里
    wrapper = json.loads(dest.read_text(encoding="utf-8"))
    assert wrapper["hint"] == "生日"
    assert "S3cret-数据库密码" not in dest.read_text(encoding="utf-8")

    (fake_config / "projects.yaml").write_text("projects:\n  - name: old\n", encoding="utf-8")
    restored = []
    monkeypatch.setattr(
        backup, "_restore_passwords",
        lambda data: restored.append(data) or 2,
    )
    result = backup.restore_backup(dest, "password123")

    assert result["files"] == ["projects.yaml"]
    assert result["passwords"] == 2
    assert "projects: []" in (fake_config / "projects.yaml").read_text(encoding="utf-8")
    assert restored[0]["connections"] == {"小院": "conn"}
    assert Path(result["backup_dir"], "projects.yaml").read_text(encoding="utf-8") == (
        "projects:\n  - name: old\n"
    )


def test_wrong_password_and_short_password(fake_config: Path, tmp_path: Path):
    dest = tmp_path / "b.csmanbak"
    backup.create_backup(dest, "password123")

    with pytest.raises(ValueError, match="密码错误"):
        backup.restore_backup(dest, "password124")
    with pytest.raises(ValueError, match="至少"):
        backup.create_backup(dest, "short")
    with pytest.raises(ValueError, match="不是 csman 备份"):
        bad = tmp_path / "bad.csmanbak"
        bad.write_text("{}", encoding="utf-8")
        backup.read_info(bad)
