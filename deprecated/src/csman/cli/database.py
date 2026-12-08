"""数据库备忘命令（不连库，只记录地址 / 账号 / 密码）。"""

from __future__ import annotations

from typing import Optional

import typer
from rich.table import Table

from .. import registry, secrets
from .base import _act, _find_project, app, console
from ..models import Database, Project


def _get_db_or_exit(p: Project, name: str) -> Database:
    db = p.databases.get(name)
    if db is None:
        msg = f"[red]项目 {p.name} 没有数据库备忘「{name}」[/red]"
        if p.databases:
            msg += f"，现有：{', '.join(p.databases)}"
        else:
            msg += f"，添加：[green]csman db-add {p.name} <名字>[/green]"
        console.print(msg)
        raise typer.Exit(1)
    return db


def _show_db(p: Project, db: Database) -> None:
    console.print(f"[bold]{p.name}[/bold] · [cyan]{db.name}[/cyan]")
    console.print(f"  类型：{db.kind or '-'}")
    console.print(f"  地址：{db.address() or '-'}")
    console.print(f"  用户：{db.username or '-'}")
    console.print(f"  备注：{db.note or '-'}")
    if secrets.cred_exists(p.name, secrets.db_key(db.name)):
        console.print(
            f"  密码：已存凭据管理器  [dim]csman db-copy-password {p.name} {db.name}[/dim]"
        )
    else:
        console.print("  密码：未设置")


@app.command("db-add")
def db_add(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="备忘名，项目内唯一，如 主库"),
    kind: str = typer.Option("", "--kind", "-k", help="类型，如 MySQL / PostgreSQL / Redis"),
    host: str = typer.Option("", "--host", "-H", help="地址"),
    port: Optional[int] = typer.Option(None, "--port", "-p", help="端口"),
    database: str = typer.Option("", "--database", "-d", help="库名"),
    user: str = typer.Option("", "--user", "-u", help="用户名"),
    note: str = typer.Option("", "--note", "-n", help="备注"),
    password: Optional[str] = typer.Option(None, "--password", help="密码（不给则隐藏输入，直接回车表示不存）"),
):
    """添加一条数据库备忘（密码存凭据管理器，不落盘）。"""
    db = Database(
        name=name, kind=kind, host=host, port=port,
        database=database, username=user, note=note,
    )
    p = _act(registry.add_database, project, db)
    if password is None:
        password = typer.prompt(f"输入数据库 {name} 的密码（直接回车跳过）", hide_input=True, default="")
    if password:
        secrets.set_secret(p.name, secrets.db_key(name), password)
        console.print(f"[green]已添加[/green] {p.name}/{name}  [dim]密码已存凭据管理器[/dim]")
    else:
        console.print(f"[green]已添加[/green] {p.name}/{name}  [dim]（未存密码）[/dim]")
    _show_db(p, db)


@app.command("db-list")
def db_list(project: str = typer.Argument(..., help="项目名")):
    """查看项目的数据库备忘。"""
    p = _find_project(project)
    if not p.databases:
        console.print(
            f"项目 {p.name} 还没有数据库备忘，添加：[green]csman db-add {p.name} <名字>[/green]"
        )
        return

    table = Table(title=f"{p.name} 的数据库备忘")
    table.add_column("名字", style="cyan", no_wrap=True)
    table.add_column("类型")
    table.add_column("地址", overflow="fold")
    table.add_column("用户")
    table.add_column("密码", style="magenta")
    table.add_column("备注", style="dim", overflow="fold")
    for db in p.databases.values():
        table.add_row(
            db.name,
            db.kind or "-",
            db.address() or "-",
            db.username or "-",
            "✓" if secrets.cred_exists(p.name, secrets.db_key(db.name)) else "—",
            db.note or "-",
        )
    console.print(table)


@app.command("db-edit")
def db_edit(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="备忘名"),
    kind: Optional[str] = typer.Option(None, "--kind", "-k", help="类型；传空字符串清除"),
    host: Optional[str] = typer.Option(None, "--host", "-H", help="地址；传空字符串清除"),
    port: Optional[int] = typer.Option(None, "--port", "-p", help="端口；传 0 清除"),
    database: Optional[str] = typer.Option(None, "--database", "-d", help="库名；传空字符串清除"),
    user: Optional[str] = typer.Option(None, "--user", "-u", help="用户名；传空字符串清除"),
    note: Optional[str] = typer.Option(None, "--note", "-n", help="备注；传空字符串清除"),
    password: Optional[str] = typer.Option(None, "--password", help="新密码；传空字符串清除"),
):
    """修改数据库备忘。不带任何 -- 选项时显示当前配置。"""
    p = _find_project(project)
    db = _get_db_or_exit(p, name)
    if all(v is None for v in (kind, host, port, database, user, note, password)):
        _show_db(p, db)
        return
    changes: dict = {}
    for key, value in (
        ("kind", kind), ("host", host), ("database", database),
        ("username", user), ("note", note),
    ):
        if value is not None:
            changes[key] = value
    if port is not None:
        changes["port"] = port or None
    updated = registry.update_database(p.name, name, **changes)
    if password is not None:
        if password:
            secrets.set_secret(p.name, secrets.db_key(name), password)
        else:
            secrets.delete_secret(p.name, secrets.db_key(name))
    console.print(f"[green]已更新[/green] {p.name}/{name}")
    _show_db(p, updated)


@app.command("db-remove")
def db_remove(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="备忘名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出一条数据库备忘（凭据管理器里的密码一起删除）。"""
    p = _find_project(project)
    db = _get_db_or_exit(p, name)
    if not yes and not typer.confirm(f"确定移出数据库备忘 {p.name}/{db.name} ?（密码也会删除）"):
        raise typer.Exit()
    registry.remove_database(p.name, db.name)
    if secrets.delete_secret(p.name, secrets.db_key(db.name)):
        console.print(f"[green]已移出[/green] {p.name}/{db.name}  [dim]密码已删除[/dim]")
    else:
        console.print(f"[green]已移出[/green] {p.name}/{db.name}")


@app.command("db-copy-password")
def db_copy_password(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="备忘名"),
):
    """复制数据库密码到剪贴板。"""
    p = _find_project(project)
    db = _get_db_or_exit(p, name)
    if not secrets.copy_secret(p.name, secrets.db_key(db.name)):
        console.print(
            f"[red]数据库「{db.name}」没有保存密码[/red]。"
            f"设置：[green]csman db-edit {p.name} {db.name} --password[/green]"
        )
        raise typer.Exit(1)
    console.print(f"[green]密码已复制到剪贴板[/green] {p.name}/{db.name}")


@app.command("db-copy-address")
def db_copy_address(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="备忘名"),
):
    """复制数据库地址（host:port/库名）到剪贴板。"""
    p = _find_project(project)
    db = _get_db_or_exit(p, name)
    text = db.address()
    if not text:
        console.print(f"[red]数据库「{db.name}」还没有填地址[/red]")
        raise typer.Exit(1)
    secrets.copy_text(text)
    console.print(f"[green]地址已复制到剪贴板[/green] {text}")
