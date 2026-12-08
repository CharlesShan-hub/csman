"""CLI 共享上下文：Typer 应用、控制台输出与通用助手。

命令实现按业务拆在 cli_*.py，由 cli.py 统一导入注册。
"""

from __future__ import annotations

import typer
from rich.console import Console

from .. import registry
from ..config import CONFIG_FILE, ensure_config, load_config
from ..models import Project

app = typer.Typer(add_completion=False, help="csman - 项目脚本与密码管理器")
console = Console()


def _config() -> dict:
    created = ensure_config()
    if created:
        console.print(f"[green]已生成默认配置[/green] {CONFIG_FILE}")
    return load_config()


def _act(fn, *args, **kwargs):
    """执行 registry / editors / runner 的写操作，ValueError 统一转红色报错退出。"""
    try:
        return fn(*args, **kwargs)
    except ValueError as e:
        console.print(f"[red]{e}[/red]")
        raise typer.Exit(1)


def _print_scripts(p: Project) -> None:
    for s in p.scripts:
        console.print(f"  [green]{s.name}[/green]  [dim]{s.cmd}[/dim]")


def _find_project(name: str) -> Project:
    projects = registry.load_projects()
    p = registry.find_project(projects, name)
    if p is None:
        console.print(f"[red]未注册项目「{name}」[/red]，当前注册表：")
        if projects:
            for p2 in projects:
                console.print(f"  - {p2.name}  [dim]({p2.path})[/dim]")
        else:
            console.print("  [dim]（空）[/dim]")
        console.print("添加项目：[green]csman project-add <名字> <路径>[/green]")
        raise typer.Exit(1)
    return p
