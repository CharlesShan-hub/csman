from pathlib import Path

import pytest

from csman import health
from csman.models import Database, Editor, OpenTarget, Project


def _use(monkeypatch, project: Project, editors: dict, default_editor: str = ""):
    monkeypatch.setattr(health, "load_projects", lambda: [project])
    monkeypatch.setattr(health, "load_editors", lambda: editors)
    monkeypatch.setattr(health, "load_config", lambda: {"editor": default_editor})


def test_healthy_project(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    root = tmp_path / "demo"
    (root / "web").mkdir(parents=True)
    (root / "justfile").write_text("build:\n    echo ok\n", encoding="utf-8")
    exe = tmp_path / "trae.exe"
    exe.write_text("", encoding="utf-8")

    project = Project(
        name="demo", path=root, has_justfile=True,
        opens={"前端": OpenTarget(name="前端", editor="Trae", dir="web")},
        default_open="前端",
        databases={"主库": Database(name="主库", kind="MySQL", host="10.0.0.1")},
    )
    _use(monkeypatch, project, {"Trae": Editor(name="Trae", path=str(exe))}, "Trae")

    result = health.check_all()
    assert result == {"projects": 1, "errors": 0, "warnings": 0, "items": []}


def test_broken_paths_and_editors(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    root = tmp_path / "demo"
    root.mkdir()

    project = Project(
        name="demo", path=root, has_justfile=False,
        opens={
            "前端": OpenTarget(name="前端", editor="Ghost", dir="missing"),
            "后端": OpenTarget(name="后端", dir="."),
        },
        default_open="已删除",
        databases={"主库": Database(name="主库")},
    )
    _use(
        monkeypatch, project,
        {"Trae": Editor(name="Trae", path=str(tmp_path / "gone.exe"))},
        "Nope",
    )

    result = health.check_all()

    messages = [i["message"] for i in result["items"]]
    assert "没有 justfile，脚本列表为空" in messages
    assert any("目录不存在" in m for m in messages)
    assert any("编辑器不可用：Ghost" in m for m in messages)
    assert any("默认打开方式「已删除」" in m for m in messages)
    assert any("缺少地址" in m for m in messages)
    assert any("exe 不存在" in m for m in messages)
    assert any("全局默认编辑器不可用：Nope" in m for m in messages)
    assert result["projects"] == 1


def test_missing_project_dir(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    project = Project(name="demo", path=tmp_path / "nope")
    _use(monkeypatch, project, {})

    result = health.check_all("DEMO")
    assert result["errors"] == 1
    assert "项目目录不存在" in result["items"][0]["message"]

    with pytest.raises(ValueError, match="未注册项目"):
        health.check_all("other")
