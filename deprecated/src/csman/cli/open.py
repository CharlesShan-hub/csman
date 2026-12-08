"""打开方式命令（用编辑器打开项目的某个目录）。"""

from __future__ import annotations

from pathlib import Path
from typing import Optional

import typer

from .. import registry, runner
from .base import _act, _config, _find_project, app, console
from ..models import OpenTarget, Project


def _pick_open(p: Project, name: Optional[str]) -> Optional[OpenTarget]:
    """挑一个打开方式：显式指定 > 项目默认(default_open) > 名为 default 的 > 唯一一个。

    有多个且无法确定时打印列表并退出；项目没配打开方式返回 None（走老逻辑）。
    """
    if not p.opens:
        return None
    if name is not None:
        t = p.opens.get(name)
        if t is None:
            names = "、".join(
                f"{n}（默认）" if n == p.default_open else n for n in p.opens
            )
            console.print(f"[red]项目 {p.name} 没有打开方式「{name}」[/red]，现有：{names}")
            raise typer.Exit(1)
        return t
    if p.default_open and p.default_open in p.opens:
        return p.opens[p.default_open]
    for t in p.opens.values():
        if t.name.lower() == "default":
            return t
    if len(p.opens) == 1:
        return next(iter(p.opens.values()))
    console.print(f"项目 {p.name} 有多个打开方式，指定一个（如 [green]csman open {p.name} {next(iter(p.opens))}[/green]，或 [green]csman open-default {p.name} <名字>[/green] 设默认）：")
    for t in p.opens.values():
        mark = "  [green](默认)[/green]" if t.name == p.default_open else ""
        editor = t.editor or "默认编辑器"
        console.print(f"  [green]{t.name}[/green]  [dim]{t.dir or '(项目根)'} · {editor}[/dim]{mark}")
    raise typer.Exit(1)


def _resolve_open_dir(p: Project, t: OpenTarget) -> Path:
    """打开方式的 dir 解析成实际目录：相对路径基于项目路径。"""
    d = Path(t.dir).expanduser() if t.dir else p.path
    if not d.is_absolute():
        d = p.path / d
    return d


def _show_open(p: Project, t: OpenTarget) -> None:
    console.print(f"[bold]{p.name}[/bold] · [cyan]{t.name}[/cyan]")
    console.print(f"  编辑器：{t.editor or '-'} [dim](空 = 全局默认)[/dim]")
    console.print(f"  目录：{t.dir or '-'} [dim](空 = 项目根)[/dim]")


@app.command("open-add")
def open_add(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="打开方式名，项目内唯一"),
    editor: str = typer.Option("", "--editor", "-e", help="编辑器（editor-add 注册的名字 / 命令 / exe 路径）"),
    directory: str = typer.Option("", "--dir", "-d", help="要打开的目录；相对项目路径或绝对路径，不给时用项目根"),
):
    """给项目添加一个打开方式，如：csman open-add 合环 前端 --editor Trae --dir frontend/vue"""
    if not editor and not directory:
        console.print("[red]--editor 和 --dir 至少给一个[/red]（都为空等于没配置）")
        raise typer.Exit(1)
    target = OpenTarget(name=name, editor=editor, dir=directory)
    _act(registry.add_open, project, target)
    p = _find_project(project)
    d = _resolve_open_dir(p, target)
    if directory and not d.is_dir():
        console.print(f"[yellow]⚠ 目录不存在：{d}[/yellow]")
    console.print(f"[green]已添加[/green] {p.name}/{name}  [dim]打开：csman open {p.name} {name}[/dim]")


@app.command("open-edit")
def open_edit(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="打开方式名"),
    editor: Optional[str] = typer.Option(None, "--editor", "-e", help="编辑器；传空字符串改回全局默认"),
    directory: Optional[str] = typer.Option(None, "--dir", "-d", help="目录；传空字符串改回项目根"),
):
    """修改打开方式。不带任何 -- 选项时显示当前配置。"""
    p = _find_project(project)
    t = p.opens.get(name)
    if t is None:
        console.print(
            f"[red]项目 {p.name} 没有打开方式「{name}」[/red]"
            + (f"，现有：{', '.join(p.opens)}" if p.opens else "")
        )
        raise typer.Exit(1)
    if editor is None and directory is None:
        _show_open(p, t)
        return
    changes: dict = {}
    if editor is not None:
        changes["editor"] = editor
    if directory is not None:
        changes["dir"] = directory
    updated = registry.update_open(p.name, name, **changes)
    d = _resolve_open_dir(p, updated)
    if directory and not d.is_dir():
        console.print(f"[yellow]⚠ 目录不存在：{d}[/yellow]")
    console.print(f"[green]已更新[/green] {p.name}/{name}")
    _show_open(p, updated)


@app.command("open-remove")
def open_remove(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="打开方式名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出一个打开方式。"""
    p = _find_project(project)
    t = p.opens.get(name)
    if t is None:
        console.print(f"[red]项目 {p.name} 没有打开方式「{name}」[/red]")
        raise typer.Exit(1)
    if not yes and not typer.confirm(f"确定移出打开方式 {p.name}/{t.name} ?"):
        raise typer.Exit()
    registry.remove_open(p.name, t.name)
    console.print(f"[green]已移出[/green] {p.name}/{t.name}")


@app.command("open-default")
def open_default(
    project: str = typer.Argument(..., help="项目名"),
    name: Optional[str] = typer.Argument(None, help="设为默认的打开方式名；不给则显示当前默认"),
    clear: bool = typer.Option(False, "--clear", "-c", help="清除项目默认打开方式"),
):
    """设置项目的默认打开方式（裸 csman open <项目> 就用它）。"""
    p = _find_project(project)
    if clear:
        registry.set_default_open(p.name, None)
        console.print(f"[green]已清除[/green] {p.name} 的默认打开方式")
        return
    if name is None:
        if p.default_open:
            console.print(f"当前默认打开方式：[green]{p.default_open}[/green]")
        else:
            console.print(
                f"未设置默认打开方式 [dim]（裸 csman open 依次回退：名为 default 的项 → 唯一一项 → 项目根）[/dim]"
            )
        console.print(f"修改：[green]csman open-default {p.name} <名字>[/green]，清除加 --clear")
        return
    _act(registry.set_default_open, p.name, name)
    console.print(f"[green]已设为默认[/green] {p.name} → {name}")


@app.command("open")
def open_project(
    project: str = typer.Argument(..., help="项目名"),
    name: Optional[str] = typer.Argument(None, help="打开方式名；不给时自动用项目默认"),
    folder: bool = typer.Option(False, "--folder", "-f", help="打开资源管理器而不是编辑器"),
):
    """用编辑器打开项目（项目配置了打开方式时按配置的编辑器和目录打开）。"""
    p = _find_project(project)
    if folder:
        runner.open_folder(p.path)
        return
    cfg = _config()
    editor = cfg.get("editor", "code")
    target_dir = p.path
    t = _pick_open(p, name)
    if t is not None:
        if t.editor:
            editor = t.editor
        target_dir = _resolve_open_dir(p, t)
    if not target_dir.is_dir():
        console.print(f"[red]目录不存在：{target_dir}[/red]，修正：csman open-edit {p.name} {t.name if t else '?'} --dir <目录>")
        raise typer.Exit(1)
    try:
        _act(runner.open_editor, target_dir, editor)
    except OSError:
        console.print(f"[red]编辑器「{editor}」启动失败[/red]，请检查：csman config editor {editor}")
        raise typer.Exit(1)
