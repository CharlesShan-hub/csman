"""隧道命令（登记 frpc 配置文件，一键在新终端启动）。"""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import typer

from .. import registry, runner
from ..models import Project, Tunnel
from .base import _act, _config, _find_project, app, console


def _get_tunnel_or_exit(p: Project, name: str) -> Tunnel:
    t = p.tunnels.get(name)
    if t is None:
        msg = f"[red]项目 {p.name} 没有隧道「{name}」[/red]"
        if p.tunnels:
            msg += f"，现有：{', '.join(p.tunnels)}"
        else:
            msg += (
                f"，添加：[green]csman tunnel-add {p.name} <名字> "
                "--config <路径>[/green]"
            )
        console.print(msg)
        raise typer.Exit(1)
    return t


@app.command("tunnel-add")
def tunnel_add(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="隧道名，项目内唯一"),
    config: str = typer.Option(
        ..., "--config", "-c", help="frpc 配置文件路径（相对项目目录或绝对路径）"
    ),
):
    """给项目登记一个 frpc 配置文件（csman tunnel-start 一键启动）。"""
    if not config.strip():
        console.print("[red]配置路径不能为空[/red]")
        raise typer.Exit(1)
    _act(registry.add_tunnel, project, name, config)
    console.print(f"[green]已添加[/green] {project}/{name} → {config}")
    console.print(f"启动：[green]csman tunnel-start {project} {name}[/green]")


@app.command("tunnel-remove")
def tunnel_remove(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="隧道名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出一个隧道。"""
    p = _find_project(project)
    t = _get_tunnel_or_exit(p, name)
    if not yes and not typer.confirm(f"确定移出隧道 {p.name}/{t.name} ?"):
        raise typer.Exit()
    registry.remove_tunnel(p.name, t.name)
    console.print(f"[green]已移出[/green] {p.name}/{t.name}")


@app.command("tunnel-start")
def tunnel_start(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="隧道名"),
):
    """在新终端窗口启动 frpc。"""
    p = _find_project(project)
    t = _get_tunnel_or_exit(p, name)

    cfg_path = Path(t.config).expanduser()
    if not cfg_path.is_absolute():
        cfg_path = p.path / cfg_path
    cfg_path = cfg_path.resolve()
    if not cfg_path.is_file():
        console.print(f"[red]配置文件不存在：{cfg_path}[/red]")
        raise typer.Exit(1)

    cfg = _config()
    terminal = runner.terminal_from_config(cfg)
    if runner._terminal_kind(terminal) == "wsl":
        # WSL 里没有 Windows 路径，转成 /mnt/...；frpc 也要在 WSL 里找
        cfg_text = runner._to_wsl_path(str(cfg_path))
        if cfg_text is None:
            console.print("[red]WSL 终端只支持盘符路径下的配置文件[/red]")
            raise typer.Exit(1)
        found = subprocess.run(
            ["wsl", "bash", "-lc", "command -v frpc"],
            capture_output=True, text=True,
        ).returncode == 0
        if not found:
            console.print("[red]WSL 里找不到 frpc[/red]，请先在 WSL 中安装 frp 客户端")
            raise typer.Exit(1)
    else:
        # 相对路径直接沿用：终端的工作目录就是项目目录
        cfg_text = t.config if not Path(t.config).is_absolute() else str(cfg_path)
        if shutil.which("frpc") is None:
            console.print(
                "[red]找不到 frpc 可执行文件[/red]，请先安装 frp 客户端并加入 PATH"
            )
            raise typer.Exit(1)

    if '"' in cfg_text:
        console.print("[red]配置路径里包含双引号，无法拼进启动命令[/red]")
        raise typer.Exit(1)

    command = f'frpc -c "{cfg_text}"'
    try:
        runner.run_in_terminal(p.path, command, terminal)
    except OSError as e:
        console.print(f"[red]启动失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已在新窗口启动[/green] {command}  [dim]({p.path})[/dim]")
