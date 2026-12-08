"""备份与恢复命令：导出 / 查看 / 恢复加密的 .csmanbak 文件。"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Optional

import typer

from .. import backup as backup_mod
from .base import app, console


def _password(confirm: bool) -> str:
    """优先取环境变量（GUI 走这条），否则隐藏输入。"""
    from_env = os.environ.get(backup_mod.ENV_PASSWORD)
    if from_env:
        return from_env
    return typer.prompt("备份密码", hide_input=True, confirmation_prompt=confirm)


@app.command("backup")
def backup(
    output: Optional[str] = typer.Option(
        None, "--output", "-o", help="保存路径（默认当前目录 csman-backup-时间.csmanbak）"
    ),
    hint: str = typer.Option("", "--hint", help="口令提示（明文保存，方便回忆）"),
):
    """导出加密备份（含已登记的项目 / 数据库 / 连接密码）。"""
    dest = Path(output).expanduser() if output else Path.cwd() / backup_mod.default_name()
    try:
        info = backup_mod.create_backup(dest, _password(confirm=True), hint)
    except Exception as e:
        console.print(f"[red]备份失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已导出备份[/green] {info['path']}")
    console.print(
        f"配置 {len(info['files'])} 个文件；密码 {info['project_passwords']} 条项目 + "
        f"{info['connection_passwords']} 条连接"
    )
    if info["hint"]:
        console.print(f"口令提示：{info['hint']}")


@app.command("backup-info")
def backup_info(path: str = typer.Argument(..., help="备份文件路径")):
    """查看备份信息（时间 / 版本 / 口令提示，不需要口令）。"""
    try:
        info = backup_mod.read_info(path)
    except Exception as e:
        console.print(f"[red]读取失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"备份时间：{info['created_at'] or '未知'}")
    console.print(f"创建版本：csman {info['csman_version'] or '未知'}")
    console.print(f"口令提示：{info['hint'] or '（无）'}")


@app.command("restore")
def restore(
    path: str = typer.Argument(..., help="备份文件路径"),
    yes: bool = typer.Option(False, "--yes", "-y", help="跳过覆盖确认"),
):
    """从加密备份恢复；覆盖前会自动保留一份当前配置。"""
    try:
        info = backup_mod.read_info(path)
    except Exception as e:
        console.print(f"[red]读取失败：{e}[/red]")
        raise typer.Exit(1)

    console.print(f"备份时间：{info['created_at'] or '未知'}（csman {info['csman_version'] or '未知'}）")
    if info["hint"]:
        console.print(f"口令提示：{info['hint']}")
    if not yes and not typer.confirm("将覆盖当前配置并写回密码，继续？", default=False):
        raise typer.Exit(0)

    try:
        result = backup_mod.restore_backup(path, _password(confirm=False))
    except Exception as e:
        console.print(f"[red]恢复失败：{e}[/red]")
        raise typer.Exit(1)

    console.print(f"[green]已恢复[/green] {len(result['files'])} 个配置文件，密码 {result['passwords']} 条")
    if result["backup_dir"]:
        console.print(f"原配置已留底：{result['backup_dir']}")
