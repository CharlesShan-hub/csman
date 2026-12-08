"""全局配置命令（config 子命令）。"""

from __future__ import annotations

import json
import shutil
from pathlib import Path
from typing import Optional

import typer

from .. import runner
from ..assets import DEFAULT_LOGO, list_logos
from ..themes import (
    APPEARANCES,
    DEFAULT_THEMES,
    THEME_ALIASES,
    THEMES,
    resolve_theme,
    system_mode,
)
from .base import _config, console
from ..config import save_config

config_app = typer.Typer(help="查看 / 修改全局配置")


@config_app.command("editor")
def config_editor(
    value: Optional[str] = typer.Argument(None, help="编辑器命令或 exe 路径；不给则显示当前设置"),
):
    """设置 csman open 使用的编辑器，如：csman config editor code 或 csman config editor D:\\...\\Code.exe"""
    cfg = _config()
    if value is None:
        cur = cfg.get("editor", "code")
        console.print(f"当前编辑器：[green]{cur}[/green]")
        try:
            exe, args = runner.resolve_editor(cur)
            suffix = f"  [dim]参数：{args}[/dim]" if args else ""
            console.print(f"  解析到：{exe}{suffix}")
        except ValueError as e:
            console.print(f"  [red]{e}[/red]")
        return
    try:
        exe, args = runner.resolve_editor(value)
    except ValueError as e:
        console.print(f"[red]{e}[/red]")
        raise typer.Exit(1)
    cfg["editor"] = value
    save_config(cfg)
    console.print(f"[green]已保存[/green] editor = {value}  [dim]→ {exe}{(' 参数：' + args) if args else ''}[/dim]")


@config_app.command("logo")
def config_logo(
    value: Optional[str] = typer.Argument(None, help="图标名；不给则显示当前设置与可选列表"),
):
    """设置 GUI 窗口图标，如：csman config logo 牛奶猫。"""
    cfg = _config()
    names = list_logos()
    if value is None:
        cur = str(cfg.get("logo") or DEFAULT_LOGO)
        console.print(f"当前图标：[green]{cur}[/green]")
        if names:
            console.print("可选：" + "、".join(names))
        else:
            console.print("[red]没有找到图标资源（assets/logos/png）[/red]")
        return
    key = value.strip()
    if key not in names:
        console.print(f"[red]没有这个图标：{value}[/red]，可选：{'、'.join(names)}")
        raise typer.Exit(1)
    cfg["logo"] = key
    save_config(cfg)
    console.print(f"[green]已保存[/green] logo = {key}")


@config_app.command("appearance")
def config_appearance(
    mode: Optional[str] = typer.Argument(None, help="dark / light / system；不给则显示当前设置"),
    theme: Optional[str] = typer.Argument(None, help="主题名（可选）：玄青 / 黛绿 / 竹青 / 米白"),
):
    """设置 GUI 外观，如：csman config appearance light 竹青。"""
    cfg = _config()
    if mode is None:
        appearance, active = resolve_theme(cfg)
        console.print(f"当前外观：[green]{APPEARANCES[appearance]}[/green]  [dim]{appearance}[/dim]")
        console.print(f"当前主题：[green]{active}[/green]")
        for key in ("dark", "light"):
            names = [name for name, p in THEMES.items() if p["mode"] == key]
            console.print(f"  {APPEARANCES[key]}主题：{'、'.join(names)}")
        return

    key = mode.strip().lower()
    if key not in APPEARANCES:
        console.print(f"[red]不支持的外观：{mode}[/red]，可选：{', '.join(APPEARANCES)}")
        raise typer.Exit(1)

    if theme is not None:
        name = THEME_ALIASES.get(theme.strip(), theme.strip())
        if name not in THEMES:
            console.print(f"[red]没有这个主题：{theme}[/red]，可选：{'、'.join(THEMES)}")
            raise typer.Exit(1)
        if key != "system" and THEMES[name]["mode"] != key:
            console.print(f"[red]{name} 是{APPEARANCES[THEMES[name]['mode']]}主题，不能配 {key} 模式[/red]")
            raise typer.Exit(1)
    else:
        current = str(cfg.get("theme") or "")
        current = THEME_ALIASES.get(current, current)
        if current not in THEMES:
            current = ""
        if key == "system":
            name = current or DEFAULT_THEMES[system_mode()]
        elif current and THEMES[current]["mode"] == key:
            name = current
        else:
            name = DEFAULT_THEMES[key]

    cfg["appearance"] = key
    cfg["theme"] = name
    save_config(cfg)
    console.print(
        f"[green]已保存[/green] appearance = {key}  theme = {name}"
        "  [dim]重启 GUI 后生效[/dim]"
    )


@config_app.command("terminal")
def config_terminal(
    value: Optional[str] = typer.Argument(None, help="终端名或终端可执行文件路径；不给则显示当前设置与可选值"),
):
    """设置新终端窗口类型。

    Windows 内置：wt / pwsh / powershell / cmd / wsl；也可以直接给 exe 路径
    （例如 scoop 安装的 pwsh.exe），按 exe 名决定启动方式。
    Linux：auto / gnome-terminal 等。
    """
    cfg = _config()
    if value is None:
        cur = str(cfg.get("terminal", next(iter(runner.TERMINALS))))
        console.print(
            f"当前终端：[green]{cur}[/green]  "
            f"[dim]{runner.TERMINALS.get(cur, '自定义路径')}[/dim]"
        )
        return
    raw = value.strip()
    key = raw.lower()
    if key in runner.TERMINALS:
        cfg["terminal"] = key
        label = runner.TERMINALS[key]
    else:
        p = Path(raw).expanduser()
        found = str(p) if p.is_file() else (shutil.which(raw) or "")
        if not found:
            console.print(
                f"[red]不支持的终端：{value}[/red]，"
                f"可选：{', '.join(runner.TERMINALS)}，或给可执行文件路径"
            )
            raise typer.Exit(1)
        cfg["terminal"] = found
        label = "自定义路径"
    save_config(cfg)
    console.print(f"[green]已保存[/green] terminal = {cfg['terminal']}  [dim]{label}[/dim]")


@config_app.command("terminal-path")
def config_terminal_path(
    key: str = typer.Argument(..., help="终端类型：wt / pwsh / powershell / cmd / wsl"),
    path: Optional[str] = typer.Argument(None, help="终端可执行文件路径；不给则显示当前设置"),
    clear: bool = typer.Option(False, "--clear", help="清除自定义路径，恢复自动探测"),
):
    """为某个终端类型指定可执行文件路径（例如 scoop 安装的 pwsh.exe）。"""
    cfg = _config()
    term = key.strip().lower()
    if term not in runner.TERMINALS:
        console.print(
            f"[red]不支持的终端：{key}[/red]，可选：{', '.join(runner.TERMINALS)}"
        )
        raise typer.Exit(1)
    paths = cfg.get("terminal_paths")
    if not isinstance(paths, dict):
        paths = {}
    if clear:
        paths.pop(term, None)
    elif path is None:
        cur = str(paths.get(term) or "")
        console.print(
            f"{term}：[green]{cur}[/green]" if cur
            else f"{term}：未设置自定义路径（自动探测）"
        )
        return
    else:
        p = Path(path).expanduser()
        if not p.is_file():
            console.print(f"[red]文件不存在：{path}[/red]")
            raise typer.Exit(1)
        kind = runner._terminal_kind(str(p))
        if runner.IS_WINDOWS and kind != term:
            console.print(
                f"[red]{p.name} 不是 {runner.TERMINALS[term]} 的可执行文件[/red]"
                f"（按文件名识别，需要 {term}.exe）"
            )
            raise typer.Exit(1)
        paths[term] = str(p)
    if paths:
        cfg["terminal_paths"] = paths
    else:
        cfg.pop("terminal_paths", None)
    save_config(cfg)
    if clear:
        console.print(f"[green]已清除[/green] {term} 的自定义路径")
    else:
        console.print(f"[green]已保存[/green] {term} → {paths[term]}")


@config_app.command("row-action")
def config_row_action(
    key: str = typer.Argument(..., help="资源动作，如 connection.edit"),
    state: Optional[str] = typer.Argument(None, help="on / off；不给则显示当前状态"),
):
    """设置某个资源动作是否直接显示在行尾（off 即收进「…」菜单）。"""
    from ..row_actions import ACTION_KEYS, ROW_ACTIONS

    for kind, actions in ROW_ACTIONS.items():
        for action in actions:
            if f"{kind}.{action['id']}" == key:
                label = action["label"]
                break
        else:
            continue
        break
    else:
        console.print(
            f"[red]未知动作：{key}[/red]，可选：{'、'.join(sorted(ACTION_KEYS))}"
        )
        raise typer.Exit(1)

    cfg = _config()
    overrides = cfg.get("row_actions")
    if not isinstance(overrides, dict):
        overrides = {}
    if state is None:
        kind = key.split(".", 1)[0]
        action_id = key.split(".", 1)[1]
        value = overrides.get(key)
        if value is None:
            value = next(
                (a.get("default", False) for a in ROW_ACTIONS[kind]
                 if a["id"] == action_id),
                False,
            )
        console.print(
            f"{key}（{label}）："
            f"{'行内显示' if value else '收进「…」菜单'}"
        )
        return

    text = state.strip().lower()
    if text not in ("on", "off"):
        console.print(f"[red]state 只能是 on / off：{state}[/red]")
        raise typer.Exit(1)
    overrides[key] = text == "on"
    cfg["row_actions"] = overrides
    save_config(cfg)
    console.print(
        f"[green]已保存[/green] {key}（{label}）= "
        f"{'行内显示' if text == 'on' else '收进「…」菜单'}"
    )


@config_app.command("row-action-move")
def config_row_action_move(
    key: str = typer.Argument(..., help="资源动作，如 connection.edit"),
    direction: str = typer.Argument(..., help="up / down"),
):
    """调整某个资源动作在行尾图标和「…」菜单里的先后顺序。"""
    from ..row_actions import ACTION_KEYS, move_action

    if key not in ACTION_KEYS:
        console.print(
            f"[red]未知动作：{key}[/red]，可选：{'、'.join(sorted(ACTION_KEYS))}"
        )
        raise typer.Exit(1)
    text = direction.strip().lower()
    if text not in ("up", "down"):
        console.print(f"[red]direction 只能是 up / down：{direction}[/red]")
        raise typer.Exit(1)

    cfg = _config()
    kind, order = move_action(cfg, key, text)
    orders = cfg.get("row_action_order")
    if not isinstance(orders, dict):
        orders = {}
    orders[kind] = order
    cfg["row_action_order"] = orders
    save_config(cfg)
    console.print(f"[green]已保存[/green] {kind} 的动作顺序：{' → '.join(order)}")


@config_app.command("row-action-reset")
def config_row_action_reset():
    """恢复默认：清空行内操作的勾选与排序配置。"""
    cfg = _config()
    cfg.pop("row_actions", None)
    cfg.pop("row_action_order", None)
    save_config(cfg)
    console.print("[green]已恢复默认[/green] 行内操作")


@config_app.command("group-move")
def config_group_move(
    name: str = typer.Argument(..., help="分组名"),
    direction: str = typer.Argument(..., help="up / down"),
):
    """调整分组在侧栏里的显示顺序。"""
    from ..models import group_order, sort_projects
    from ..registry import load_projects

    text = direction.strip().lower()
    if text not in ("up", "down"):
        console.print(f"[red]direction 只能是 up / down：{direction}[/red]")
        raise typer.Exit(1)

    cfg = _config()
    projects = load_projects()
    sort_projects(projects, list(cfg.get("groups") or []))
    order = group_order(projects)
    if name not in order:
        console.print(f"[red]没有这个分组：{name}[/red]，可选：{'、'.join(order)}")
        raise typer.Exit(1)
    index = order.index(name)
    target = index - 1 if text == "up" else index + 1
    if 0 <= target < len(order):
        order[index], order[target] = order[target], order[index]
    cfg["groups"] = order
    save_config(cfg)
    console.print(f"[green]已保存[/green] 分组顺序：{' → '.join(order)}")


@config_app.command("show")
def config_show(
    json_output: bool = typer.Option(False, "--json", help="以 JSON 输出（供 GUI 读取）"),
):
    """查看全部全局配置。"""
    cfg = _config()
    if json_output:
        print(json.dumps(cfg, ensure_ascii=False, indent=2))
        return
    for k, v in cfg.items():
        console.print(f"  {k}：[green]{v}[/green]")
