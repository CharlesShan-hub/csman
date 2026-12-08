"""体检命令：检查项目路径、打开方式、编辑器是否还能用。"""

from __future__ import annotations

import json

import typer

from .. import health
from .base import app, console


@app.command("doctor")
def doctor(
    project: str = typer.Argument(None, help="只检查某个项目（默认检查全部）"),
    as_json: bool = typer.Option(False, "--json", help="输出 JSON"),
):
    """项目体检：找出失效的目录、编辑器与失效配置。"""
    try:
        result = health.check_all(project)
    except Exception as e:
        console.print(f"[red]体检失败：{e}[/red]")
        raise typer.Exit(1)

    if as_json:
        console.print(json.dumps(result, ensure_ascii=False, indent=2))
        raise typer.Exit(1 if result["errors"] else 0)

    if not result["items"]:
        console.print(f"[green]体检通过[/green]：{result['projects']} 个项目，没有发现失效项")
        return

    for item in result["items"]:
        mark = "[red]✕[/red]" if item["level"] == "error" else "[yellow]![/yellow]"
        who = f"[bold]{item['project']}[/bold] · " if item["project"] else ""
        console.print(f"{mark} {who}{item['message']}")

    console.print(
        f"[dim]检查 {result['projects']} 个项目："
        f"{result['errors']} 个错误，{result['warnings']} 个提示[/dim]"
    )
    if result["errors"]:
        raise typer.Exit(1)
