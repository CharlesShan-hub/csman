"""链接命令（任意网址：内网系统 / Git 仓库 / 文档 / Jira）。"""

from __future__ import annotations

from typing import Optional

import typer

from .. import registry, runner
from .base import _find_project, app, console
from ..models import Project, Site


def _show_site(p: Project, s: Site) -> None:
    console.print(f"[bold]{p.name}[/bold] · [cyan]{s.name}[/cyan]")
    console.print(f"  网址：{s.url}")
    if s.description:
        console.print(f"  描述：{s.description}")


def _get_site_or_exit(p: Project, name: str) -> Site:
    s = p.sites.get(name)
    if s is None:
        msg = f"[red]项目 {p.name} 没有链接「{name}」[/red]"
        if p.sites:
            msg += f"，现有：{', '.join(p.sites)}"
        else:
            msg += f"，添加：[green]csman site-add {p.name} <名字> <网址>[/green]"
        console.print(msg)
        raise typer.Exit(1)
    return s


@app.command("site")
def site_open(
    project: str = typer.Argument(..., help="项目名"),
    name: Optional[str] = typer.Argument(None, help="链接名；不给则只有一个链接时直接打开"),
):
    """在浏览器里打开项目的链接。"""
    p = _find_project(project)
    if not p.sites:
        console.print(
            f"项目 {p.name} 还没有链接，添加：[green]csman site-add {p.name} <名字> <网址>[/green]"
        )
        raise typer.Exit(1)
    if name is None:
        if len(p.sites) == 1:
            name = next(iter(p.sites))
        else:
            console.print(f"项目 {p.name} 有多个链接，指定一个：")
            for s in p.sites.values():
                console.print(f"  [green]{s.name}[/green]  [dim]{s.url}[/dim]")
            raise typer.Exit(1)
    s = _get_site_or_exit(p, name)
    try:
        runner.open_url(s.url)
    except OSError as e:
        console.print(f"[red]打开失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已在浏览器打开[/green] {s.name}  [dim]{s.url}[/dim]")


@app.command("site-add")
def site_add(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="链接名，项目内唯一，如 Jenkins"),
    url: str = typer.Argument(..., help="网址，如 http://192.168.1.5:8080"),
    desc: str = typer.Option("", "--desc", "-d", help="描述"),
):
    """给项目添加一个链接（csman site 一键浏览器打开）。"""
    site = Site(name=name, url=url, description=desc)
    try:
        registry.add_site(project, site)
    except ValueError as e:
        console.print(f"[red]{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已添加[/green] {project}/{name} → {url}")
    console.print(f"打开：[green]csman site {project} {name}[/green]")


@app.command("site-edit")
def site_edit(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="链接名"),
    url: Optional[str] = typer.Option(None, "--url", help="新网址"),
    desc: Optional[str] = typer.Option(None, "--desc", "-d", help="描述；传空字符串清除"),
):
    """修改链接。不带任何 -- 选项时显示当前配置。"""
    p = _find_project(project)
    s = _get_site_or_exit(p, name)
    if url is None and desc is None:
        _show_site(p, s)
        return
    changes: dict = {}
    if url is not None:
        changes["url"] = url
    if desc is not None:
        changes["description"] = desc
    updated = registry.update_site(p.name, name, **changes)
    console.print(f"[green]已更新[/green] {p.name}/{name}")
    _show_site(p, updated)


@app.command("site-remove")
def site_remove(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="链接名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出一个链接。"""
    p = _find_project(project)
    s = _get_site_or_exit(p, name)
    if not yes and not typer.confirm(f"确定移出链接 {p.name}/{s.name} ?"):
        raise typer.Exit()
    registry.remove_site(p.name, s.name)
    console.print(f"[green]已移出[/green] {p.name}/{s.name}")
