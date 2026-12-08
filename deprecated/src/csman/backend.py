"""csman 与 GUI 的共享接口：读直读文件、写走 CLI 子进程。

读路径（project-list / config / editor-list / connection-list）是高频操作，进程内直接读 yaml，
省掉每次 ~400ms 的子进程启动 + 库导入；写动作（run / ssh / add / edit /
remove）必须走 CLI，保证校验、凭据管理器等副作用与命令行完全一致。
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path


def _csman_exe() -> str:
    """定位 csman 可执行文件。"""
    if getattr(sys, "frozen", False):  # PyInstaller 打包后，自己就是 csman.exe
        return sys.executable
    exe = shutil.which("csman")
    if exe:
        return exe
    # pip 装进虚拟环境时，可执行文件和 python 在同一层（Scripts / bin）
    for cand in (Path(sys.executable).with_name("csman.exe"), Path(sys.executable).with_name("csman")):
        if cand.is_file():
            return str(cand)
    raise FileNotFoundError("找不到 csman 命令（请先 pip install -e . 或检查 PATH）")


def csman_exe() -> str:
    """当前 csman 可执行文件路径（GUI 展示与加入 PATH 用）。"""
    return _csman_exe()


def cs_run(*args: str, env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    """调用一次 csman 子命令（写动作专用）。env 用于传口令等不便进命令行的参数。"""
    return subprocess.run(
        [_csman_exe(), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        env={**os.environ, **(env or {})},
    )


def _wrap(err: Exception, cmd: str) -> RuntimeError:
    return RuntimeError(f"{cmd} 读取失败：{err}")


def load_projects_json() -> list[dict]:
    """项目数据（进程内直读 projects.yaml，结构与排序同 csman project-list --json）。"""
    try:
        from .config import load_config
        from .models import sort_projects
        from .registry import load_projects

        projects = load_projects()
        sort_projects(projects, list(load_config().get("groups") or []))
        return [p.to_json_dict() for p in projects]
    except Exception as e:
        raise _wrap(e, "projects.yaml") from e


def load_connections_json() -> list[dict]:
    """全局连接注册表（进程内直读 connections.yaml，结构同 csman connection-list --json）。"""
    try:
        from . import secrets
        from .connections import load_connections

        conns = sorted(
            load_connections().values(),
            key=lambda c: (c.name.casefold(), c.host.casefold()),
        )
        return [c.to_json_dict(secrets.cred_exists_global(c.name)) for c in conns]
    except Exception as e:
        raise _wrap(e, "connections.yaml") from e


def load_config_json() -> dict:
    """全局配置（进程内直读 config.yaml，结构同 csman config show --json）。"""
    try:
        from .config import load_config

        return dict(load_config())
    except Exception as e:
        raise _wrap(e, "config.yaml") from e


def load_health_json(project: str | None = None) -> dict:
    """体检结果（进程内只读检查，不走子进程）。"""
    try:
        from . import health

        return health.check_all(project)
    except Exception as e:
        raise RuntimeError(f"体检失败：{e}") from e


def load_editors_json() -> list[dict]:
    """编辑器注册表（进程内直读 editors.yaml，结构同 csman editor-list --json）。"""
    try:
        from .config import load_config
        from .editors import load_editors

        default_name = str(load_config().get("editor", "")).lower()
        return [
            {
                "name": e.name,
                "path": e.path,
                "args": e.args,
                "is_default": e.name.lower() == default_name,
            }
            for e in load_editors().values()
        ]
    except Exception as e:
        raise _wrap(e, "editors.yaml") from e
