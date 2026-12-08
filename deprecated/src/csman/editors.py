"""编辑器注册表：~/.csman/editors.yaml。

手动注册多个编辑器/IDE，`csman config editor <名字>` 选默认。
路径支持 exe、.lnk 快捷方式或含快捷方式的文件夹（自动解析出真实 exe）。
"""

from __future__ import annotations

from pathlib import Path

import yaml

from . import runner
from .config import CONFIG_DIR
from .models import Editor
from .storage import atomic_write_text

EDITORS_FILE = CONFIG_DIR / "editors.yaml"


def load_editors() -> dict[str, Editor]:
    if not EDITORS_FILE.exists():
        return {}
    with EDITORS_FILE.open("r", encoding="utf-8") as f:
        data = yaml.safe_load(f) or {}
    return {
        str(name): Editor(
            name=str(name),
            path=str((val or {}).get("path", "")),
            args=str((val or {}).get("args", "")),
        )
        for name, val in (data.get("editors") or {}).items()
    }


def save_editors(editors: dict[str, Editor]) -> None:
    data = {
        "editors": {
            e.name: ({"path": e.path} if not e.args else {"path": e.path, "args": e.args})
            for e in editors.values()
        }
    }
    atomic_write_text(
        EDITORS_FILE, yaml.safe_dump(data, allow_unicode=True, sort_keys=False)
    )


def find_editor(editors: dict[str, Editor] | str, name: str | None = None) -> Editor | None:
    """按名字找编辑器（不区分大小写）。

    兼容两种用法：find_editor(name) 或 find_editor(已加载的注册表, name)。
    """
    if name is None:
        name = editors  # type: ignore[assignment]
        editors = load_editors()
    name = str(name).lower()
    for e in editors.values():
        if e.name.lower() == name:
            return e
    return None


def _resolve_exe_path(raw: str) -> str:
    """把用户给的路径解析成真实 exe：exe 原样、.lnk 解析目标、文件夹里找。"""
    p = Path(raw).expanduser()
    if p.is_file():
        if p.suffix.lower() == ".lnk":
            target = runner.resolve_lnk(p)
            if target and Path(target).is_file():
                return target
            raise ValueError(f"快捷方式目标不存在：{target or p}")
        return str(p)
    if p.is_dir():
        # 文件夹：先找 .lnk（跳过卸载类），再直接找 exe
        for lnk in sorted(p.glob("*.lnk")):
            if "uninstall" in lnk.stem.lower() or "卸载" in lnk.stem:
                continue
            target = runner.resolve_lnk(lnk)
            if target and target.lower().endswith(".exe") and Path(target).is_file():
                return target
        for exe in sorted(p.glob("*.exe")):
            if "uninstall" in exe.stem.lower() or "卸载" in exe.stem:
                continue
            return str(exe)
        raise ValueError(f"目录里没找到 exe 或 lnk：{p}")
    raise ValueError(f"路径不存在：{p}")


def add_editor(name: str, path: str, args: str = "") -> Editor:
    if not name.strip():
        raise ValueError("编辑器名不能为空")
    editors = load_editors()
    if find_editor(editors, name) is not None:
        raise ValueError(f"编辑器名已存在：{name}")
    exe = _resolve_exe_path(path)
    e = Editor(name=name.strip(), path=exe, args=args.strip())
    editors[e.name] = e
    save_editors(editors)
    return e


def update_editor(
    name: str,
    new_name: str | None = None,
    path: str | None = None,
    args: str | None = None,
) -> Editor:
    """修改编辑器。传 None 表示不改；args 传空字符串表示清除。"""
    editors = load_editors()
    e = find_editor(editors, name)
    if e is None:
        raise ValueError(f"未注册编辑器：{name}")
    if new_name is not None and new_name != e.name:
        if not new_name.strip():
            raise ValueError("编辑器名不能为空")
        if find_editor(editors, new_name) is not None:
            raise ValueError(f"编辑器名已存在：{new_name}")
        del editors[e.name]
        e.name = new_name.strip()
        editors[e.name] = e
    if path is not None:
        e.path = _resolve_exe_path(path)
    if args is not None:
        e.args = args.strip()
    save_editors(editors)
    return e


def remove_editor(name: str) -> Editor:
    editors = load_editors()
    e = find_editor(editors, name)
    if e is None:
        raise ValueError(f"未注册编辑器：{name}")
    del editors[e.name]
    save_editors(editors)
    return e
