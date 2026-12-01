"""项目体检：只查本地能否点得动，不发网络请求。

检查项：项目目录、justfile、打开方式目录、打开方式编辑器、全局编辑器 exe、
全局默认编辑器是否可用、数据库备忘是否缺地址。
"""

from __future__ import annotations

import os
import shutil
from pathlib import Path

from .config import load_config
from .editors import load_editors
from .models import Project
from .registry import load_projects


def _item(level: str, project: str, message: str) -> dict:
    return {"level": level, "project": project, "message": message}


def check_project(project: Project, editors: dict) -> list[dict]:
    name = project.name
    items: list[dict] = []
    root = project.path

    if not root.exists():
        items.append(_item("error", name, f"项目目录不存在：{root}"))
    elif not root.is_dir():
        items.append(_item("error", name, f"项目路径不是目录：{root}"))
    else:
        if not project.has_justfile:
            items.append(_item("warn", name, "没有 justfile，脚本列表为空"))
        for target in project.opens.values():
            folder = Path(target.dir).expanduser() if target.dir else root
            if not folder.is_absolute():
                folder = root / folder
            if not folder.is_dir():
                items.append(
                    _item("error", name, f"打开方式「{target.name}」目录不存在：{folder}")
                )
            if target.editor and not _editor_ok(target.editor, editors):
                items.append(
                    _item("error", name, f"打开方式「{target.name}」的编辑器不可用：{target.editor}")
                )
        if project.default_open and project.default_open not in project.opens:
            items.append(
                _item("error", name, f"默认打开方式「{project.default_open}」已不存在")
            )

    for db in project.databases.values():
        if not db.host:
            items.append(_item("warn", name, f"数据库「{db.name}」缺少地址"))

    return items


def check_editors(editors: dict) -> list[dict]:
    items = []
    for editor in editors.values():
        if not Path(editor.path).expanduser().is_file():
            items.append(_item("error", "", f"编辑器「{editor.name}」的 exe 不存在：{editor.path}"))

    default = str(load_config().get("editor") or "").strip()
    if default and not _editor_ok(default, editors):
        items.append(_item("warn", "", f"全局默认编辑器不可用：{default}"))
    return items


def _editor_ok(value: str, editors: dict) -> bool:
    """与 runner.resolve_editor 的判定顺序一致，避免误报。

    注册表 → PATH → 直接路径 → 常见安装位置。
    """
    if any(e.name.lower() == value.lower() for e in editors.values()):
        return True
    if shutil.which(value):
        return True
    if Path(value).expanduser().is_file():
        return True
    from .runner import EDITOR_CANDIDATES

    return any(Path(os.path.expandvars(raw)).is_file() for raw in EDITOR_CANDIDATES)


def check_all(project: str | None = None) -> dict:
    projects = load_projects()
    if project is not None:
        wanted = project.lower()
        projects = [p for p in projects if p.name.lower() == wanted]
        if not projects:
            raise ValueError(f"未注册项目：{project}")

    editors = load_editors()
    items: list[dict] = []
    for p in projects:
        items.extend(check_project(p, editors))
    if project is None:
        items.extend(check_editors(editors))

    return {
        "projects": len(projects),
        "errors": sum(1 for i in items if i["level"] == "error"),
        "warnings": sum(1 for i in items if i["level"] == "warn"),
        "items": items,
    }
