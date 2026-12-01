"""密码簿命令（secret 子命令，存 Windows 凭据管理器）。"""

from __future__ import annotations

from typing import Optional

import typer
from rich.table import Table

from .. import registry, secrets
from .base import _act, _find_project, console

secret_app = typer.Typer(help="密码管理（存 Windows 凭据管理器）")


def _get_secret_or_exit(project: str, key: str):
    p = _find_project(project)
    sec = p.secrets.get(key)
    if sec is None:
        msg = f"[red]项目 {p.name} 没有密钥「{key}」[/red]"
        if p.secrets:
            msg += f"，现有：{', '.join(p.secrets)}"
        else:
            msg += f"，添加：[green]csman secret add {p.name} <键名>[/green]"
        console.print(msg)
        raise typer.Exit(1)
    return p, sec


@secret_app.command("add")
def secret_add(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名，项目内唯一"),
    desc: str = typer.Option("", "--desc", "-d", help="备注"),
    value: Optional[str] = typer.Option(None, "--value", help="密码（不给则隐藏输入，直接回车表示先不存）"),
):
    """在项目里声明一个密钥（可选同时保存密码）。"""
    p = _act(registry.add_secret, project, key, desc)
    if value is None:
        value = typer.prompt(f"输入 {p.name}/{key} 的密码（直接回车跳过）", hide_input=True, default="")
    if value:
        secrets.set_secret(p.name, key, value)
        console.print(f"[green]已添加[/green] {p.name}/{key}  [dim]密码已存凭据管理器[/dim]")
    else:
        console.print(f"[green]已添加[/green] {p.name}/{key}  [dim]（未存密码）[/dim]")


@secret_app.command("edit")
def secret_edit(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
    desc: Optional[str] = typer.Option(None, "--desc", "-d", help="备注；传空字符串清除"),
    value: Optional[str] = typer.Option(None, "--value", help="新密码；传空字符串清除"),
    clear: bool = typer.Option(False, "--clear", "-c", help="清除已保存的密码"),
):
    """修改密钥备注或密码。不带任何 -- 选项时显示当前状态。"""
    p, sec = _get_secret_or_exit(project, key)
    if desc is None and value is None and not clear:
        console.print(f"[bold]{p.name}[/bold] · [cyan]{sec.key}[/cyan]")
        console.print(f"  备注：{sec.description or '-'}")
        has = secrets.cred_exists(p.name, key)
        console.print("  密码：已设置" if has else "  密码：未设置")
        return
    if desc is not None:
        registry.update_secret(p.name, key, desc)
    if clear or value == "":
        secrets.delete_secret(p.name, key)
    elif value:
        secrets.set_secret(p.name, key, value)
    console.print(f"[green]已更新[/green] {p.name}/{key}")


@secret_app.command("remove")
def secret_remove(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移除密钥声明（凭据管理器里的密码一起删除）。"""
    p, sec = _get_secret_or_exit(project, key)
    if not yes and not typer.confirm(f"确定移除密钥 {p.name}/{sec.key} ?（密码也会删除）"):
        raise typer.Exit()
    registry.remove_secret(p.name, sec.key)
    if secrets.delete_secret(p.name, sec.key):
        console.print(f"[green]已移除[/green] {p.name}/{sec.key}  [dim]密码已删除[/dim]")
    else:
        console.print(f"[green]已移除[/green] {p.name}/{sec.key}")


@secret_app.command("set")
def secret_set(
    project: str = typer.Argument(..., help="项目名（凭据管理器里的标识）"),
    key: str = typer.Argument(..., help="密钥名，如 db_password"),
    value: Optional[str] = typer.Option(None, "--value", help="直接传值（默认隐藏输入）"),
):
    """保存密码到 Windows 凭据管理器。"""
    if value is None:
        value = typer.prompt(f"输入 {project}/{key} 的值", hide_input=True)
    secrets.set_secret(project, key, value)
    console.print(f"[green]已保存[/green] {project}/{key}")


@secret_app.command("get")
def secret_get(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
):
    """在终端里显示密码（谨慎使用）。"""
    value = secrets.get_secret(project, key)
    if value is None:
        console.print(f"[red]{project}/{key} 未设置[/red]")
        raise typer.Exit(1)
    console.print(value)


@secret_app.command("copy")
def secret_copy(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
):
    """复制密码到剪贴板。"""
    if secrets.copy_secret(project, key):
        console.print(f"[green]已复制到剪贴板[/green] {project}/{key}")
    else:
        console.print(f"[red]{project}/{key} 未设置[/red]")
        raise typer.Exit(1)


@secret_app.command("delete")
def secret_delete(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """删除密码。"""
    if not yes and not typer.confirm(f"确定删除 {project}/{key} ?"):
        raise typer.Exit()
    if secrets.delete_secret(project, key):
        console.print(f"[green]已删除[/green] {project}/{key}")
    else:
        console.print(f"[red]{project}/{key} 不存在或删除失败[/red]")


@secret_app.command("list")
def secret_list(project: str = typer.Argument(..., help="项目名")):
    """列出某项目声明的密钥及是否已设置。"""
    p = _find_project(project)
    if not p.secrets:
        console.print(f"项目 {p.name} 没有声明任何密钥（在 {registry.PROJECTS_FILE} 的 secrets 里声明）")
        return
    checks = secrets.check_secrets(p.name, list(p.secrets))
    table = Table(title=f"{p.name} 的密钥")
    table.add_column("键", style="magenta")
    table.add_column("状态")
    table.add_column("备注", style="dim")
    for k, ok in checks.items():
        table.add_row(
            k,
            "[green]已设置[/green]" if ok else "[red]未设置[/red]",
            p.secrets[k].description,
        )
    console.print(table)
