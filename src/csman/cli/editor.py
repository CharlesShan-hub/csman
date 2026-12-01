"""编辑器注册表命令。"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Optional

import typer

from .. import editors
from .base import _act, _config, app, console
from ..config import save_config
from ..models import Editor


def _show_editor(e: Editor) -> None:
    cfg = _config()
    is_default = str(cfg.get("editor", "code")).lower() == e.name.lower()
    console.print(f"[bold]{e.name}[/bold]" + (" [dim]（默认）[/dim]" if is_default else ""))
    console.print(f"  exe：{e.path}")
    if e.args:
        console.print(f"  参数：{e.args}")
    if not Path(e.path).is_file():
        console.print(f"  [red]⚠ exe 不存在[/red]，修正：csman editor-edit {e.name} --path <路径>")


@app.command("editor-add")
def editor_add(
    name: str = typer.Argument(..., help="编辑器名，必须唯一"),
    path: str = typer.Argument(..., help="exe、.lnk 快捷方式或含快捷方式的文件夹"),
    args: str = typer.Option("", "--args", help="启动附加参数，空格分隔"),
    default: bool = typer.Option(False, "--default", help="同时设为默认编辑器"),
):
    """注册编辑器，如：csman editor-add TraeCN "C:\\...\\Programs\\Trae CN" --default"""
    e = _act(editors.add_editor, name, path, args)
    console.print(f"[green]已注册[/green] {e.name} → {e.path}")
    if default:
        cfg = _config()
        cfg["editor"] = e.name
        save_config(cfg)
        console.print("已设为默认编辑器")
    else:
        console.print(f"[dim]设为默认：csman config editor {e.name}[/dim]")


@app.command("editor-list")
def editor_list(
    json_output: bool = typer.Option(False, "--json", help="以 JSON 输出（供 GUI 读取）"),
):
    """列出已注册的编辑器。"""
    eds = editors.load_editors()
    default_name = str(_config().get("editor", "")).lower()
    if json_output:
        print(
            json.dumps(
                [
                    {
                        "name": e.name,
                        "path": e.path,
                        "args": e.args,
                        "is_default": e.name.lower() == default_name,
                    }
                    for e in eds.values()
                ],
                ensure_ascii=False,
                indent=2,
            )
        )
        return
    if not eds:
        console.print("还没有注册编辑器，添加：[green]csman editor-add <名字> <exe/lnk/文件夹>[/green]")
        return
    for e in eds.values():
        mark = "  [green](默认)[/green]" if e.name.lower() == default_name else ""
        suffix = f"  [dim]参数：{e.args}[/dim]" if e.args else ""
        console.print(f"  [green]{e.name}[/green]  {e.path}{suffix}{mark}")


@app.command("editor-edit")
def editor_edit(
    name: str = typer.Argument(..., help="编辑器名"),
    new_name: Optional[str] = typer.Option(None, "--name", help="新名字"),
    path: Optional[str] = typer.Option(None, "--path", help="新的 exe / lnk / 文件夹路径"),
    args: Optional[str] = typer.Option(None, "--args", help="启动附加参数；传空字符串清除"),
):
    """修改编辑器。不带任何 -- 选项时显示当前配置。"""
    e = editors.find_editor(name)
    if e is None:
        console.print(f"[red]未注册编辑器「{name}」[/red]，已注册：{', '.join(editors.load_editors()) or '（无）'}")
        raise typer.Exit(1)
    if all(v is None for v in (new_name, path, args)):
        _show_editor(e)
        return
    e2 = _act(editors.update_editor, name, new_name=new_name, path=path, args=args)
    cfg = _config()
    if new_name and str(cfg.get("editor", "")).lower() == name.lower():
        cfg["editor"] = e2.name
        save_config(cfg)
    console.print("[green]已更新[/green]")
    _show_editor(e2)


@app.command("editor-remove")
def editor_remove(
    name: str = typer.Argument(..., help="编辑器名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出编辑器注册表。"""
    e = editors.find_editor(name)
    if e is None:
        console.print(f"[red]未注册编辑器「{name}」[/red]")
        raise typer.Exit(1)
    if not yes and not typer.confirm(f"确定移出编辑器 {e.name} ?"):
        raise typer.Exit()
    _act(editors.remove_editor, name)
    console.print(f"[green]已移出[/green] {e.name}")
    cfg = _config()
    if str(cfg.get("editor", "")).lower() == e.name.lower():
        console.print("[yellow]注意：默认编辑器还指向它[/yellow]，重新设置：csman config editor <名字>")
