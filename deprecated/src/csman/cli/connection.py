"""SSH 与全局连接命令。"""

from __future__ import annotations

import json
from typing import Optional

import typer
from rich.table import Table

from .. import connections, registry, runner, secrets
from .base import _act, _config, _find_project, app, console
from ..models import Connection, Project


@app.command()
def ssh(
    project: str = typer.Argument(..., help="项目名"),
    conn: str = typer.Option("ssh", "--conn", "-c", help="连接名，默认 ssh"),
):
    """在新终端窗口里 SSH 连接项目。"""
    p = _find_project(project)
    c = p.get_connection(conn)
    if c is None or not c.host:
        console.print(
            f"[red]项目 {p.name} 没有可用的「{conn}」连接[/red]，"
            f"先引用全局连接：[green]csman project-connection-add {p.name} <连接名>[/green]"
        )
        raise typer.Exit(1)
    target = f"{c.user}@{c.host}" if c.user else c.host
    cfg = _config()
    password = secrets.get_global_secret(c.name)
    env = runner.ssh_askpass_env(password) if password else None
    # 首连自动接受新主机密钥：askpass 被强制接管时，确认指纹会反复弹同一问题
    # 导致死循环；已记录且发生变更的密钥仍然会直接失败。
    command = runner.ssh_command(c.user, c.host, c.port, accept_new=True)
    runner.run_in_terminal(
        p.path, command, runner.terminal_from_config(cfg),
        extra_env=env,
    )
    if env:
        console.print(f"[green]已在新窗口发起连接[/green] {target}  [dim]密码将自动输入[/dim]")
    else:
        hint = f"  [dim]未存密码：csman connection-edit {c.name} --password[/dim]"
        console.print(f"[green]已在新窗口发起连接[/green] {target}{hint}")


def _parse_address(address: str) -> tuple[str, Optional[int]]:
    """解析 host 或 host:port（按最后一个冒号切，端口必须是数字）。"""
    if ":" in address:
        host, _, port_str = address.rpartition(":")
        if host and port_str.isdigit():
            return host, int(port_str)
    return address, None


def _get_connection_or_exit(p: Project, name: str) -> Connection:
    c = p.get_connection(name)
    if c is None:
        console.print(f"[red]项目 {p.name} 没有连接「{name}」[/red]")
        if p.connections:
            console.print("现有连接：" + ", ".join(p.connections))
        else:
            console.print(
                f"引用连接：[green]csman project-connection-add {p.name} <连接名>[/green]"
            )
            console.print("查看全局连接：[green]csman connection-list[/green]")
        raise typer.Exit(1)
    return c


def _show_connection(c: Connection, project: str = "") -> None:
    title = f"[bold]{project}[/bold] · " if project else ""
    console.print(f"{title}[cyan]{c.name}[/cyan]")
    console.print(f"  地址：{c.host}{':' + str(c.port) if c.port else ''}")
    console.print(f"  用户：{c.user or '-'}")
    if secrets.cred_exists_global(c.name):
        console.print(
            f"  密码：已存凭据管理器  [dim]csman connection-copy-password {c.name}[/dim]"
        )
    else:
        console.print("  密码：未设置")
    if c.url:
        console.print(f"  URL：{c.url}")


@app.command("connection-add")
def connection_add(
    name: str = typer.Argument(..., help="连接名，全局唯一"),
    user: str = typer.Argument("", help="登录用户"),
    address: str = typer.Argument(..., help="地址：host 或 host:port"),
    port: Optional[int] = typer.Option(None, "--port", "-p", help="端口（覆盖地址里带的端口）"),
    password: Optional[str] = typer.Option(None, "--password", help="密码（不给则隐藏输入，直接回车表示不存密码）"),
    url: str = typer.Option("", "--url", help="完整连接串（可选）"),
):
    """添加一条全局连接（密码存系统凭据管理器，不落盘）。"""
    host, addr_port = _parse_address(address)
    conn = Connection(
        name=name,
        host=host,
        port=port if port is not None else addr_port,
        user=user,
        url=url,
    )
    conn = _act(connections.add_connection, conn)
    if password is None:
        password = typer.prompt(f"输入全局连接 {conn.name} 的密码（直接回车跳过）", hide_input=True, default="")
    if password:
        secrets.set_global_secret(conn.name, password)
        console.print(f"[green]已添加[/green] {conn.name}  [dim]密码已存凭据管理器[/dim]")
    else:
        console.print(f"[green]已添加[/green] {conn.name}  [dim]（未存密码）[/dim]")
    _show_connection(conn)
    console.print(f"引用到项目：[green]csman project-connection-add <项目> {conn.name}[/green]")


@app.command("connection-list")
def connection_list(
    json_output: bool = typer.Option(False, "--json", help="以 JSON 输出（供 GUI / 脚本调用）"),
):
    """列出所有全局连接。"""
    conns = sorted(
        connections.load_connections().values(),
        key=lambda c: (c.name.casefold(), c.host.casefold()),
    )
    entries = [c.to_json_dict(secrets.cred_exists_global(c.name)) for c in conns]
    if json_output:
        print(json.dumps(entries, ensure_ascii=False, indent=2))
        return
    if not conns:
        console.print("还没有全局连接，先添加：")
        console.print("  [green]csman connection-add <名字> <用户> <地址>[/green]")
        return

    table = Table(title=f"共 {len(conns)} 个全局连接")
    table.add_column("连接", style="cyan", no_wrap=True)
    table.add_column("地址")
    table.add_column("用户")
    table.add_column("密码", style="magenta")
    table.add_column("引用项目", style="green", overflow="fold")
    for c in conns:
        refs = registry.projects_referencing(c.name)
        table.add_row(
            c.name,
            f"{c.host}{':' + str(c.port) if c.port else ''}",
            c.user or "-",
            "✓" if secrets.cred_exists_global(c.name) else "—",
            ", ".join(refs) or "-",
        )
    console.print(table)


@app.command("connection-edit")
def connection_edit(
    name: str = typer.Argument(..., help="连接名"),
    new_name: Optional[str] = typer.Option(None, "--name", help="新连接名（项目引用一起更新）"),
    user: Optional[str] = typer.Option(None, "--user", help="登录用户"),
    host: Optional[str] = typer.Option(None, "--host", help="地址：host 或 host:port"),
    port: Optional[int] = typer.Option(None, "--port", help="端口"),
    password: Optional[str] = typer.Option(None, "--password", help="新密码；传空字符串表示清除密码"),
    url: Optional[str] = typer.Option(None, "--url", help="完整连接串"),
):
    """修改全局连接。不带任何 -- 选项时显示当前配置。"""
    current = connections.find_connection(name)
    if current is None:
        console.print(f"[red]没有连接「{name}」[/red]。查看：[green]csman connection-list[/green]")
        raise typer.Exit(1)

    if all(v is None for v in (new_name, user, host, port, password, url)):
        _show_connection(current)
        return

    new_host, host_port = (current.host, current.port)
    if host is not None:
        new_host, host_port = _parse_address(host)
    new_port = port if port is not None else host_port
    updated = Connection(
        name=new_name or current.name,
        host=new_host,
        port=new_port,
        user=user if user is not None else current.user,
        url=url if url is not None else current.url,
    )
    renamed = updated.name.lower() != current.name.lower()
    updated = _act(connections.update_connection, current.name, updated)

    if password is not None:
        if password:
            secrets.set_global_secret(updated.name, password)
        else:
            secrets.delete_global_secret(updated.name)
    if renamed:
        if password is not None:
            secrets.delete_global_secret(current.name)
        else:
            secrets.migrate_global_secret(current.name, updated.name)

    console.print(f"[green]已更新[/green] {updated.name}" + ("  [dim]项目引用已同步[/dim]" if renamed else ""))
    _show_connection(updated)


@app.command("connection-remove")
def connection_remove(
    name: str = typer.Argument(..., help="连接名"),
    force: bool = typer.Option(False, "--force", "-f", help="仍被项目引用时强制删除并摘除引用"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出全局连接（凭据管理器里的密码一起删除）。"""
    current = connections.find_connection(name)
    if current is None:
        console.print(f"[red]没有连接「{name}」[/red]。查看：[green]csman connection-list[/green]")
        raise typer.Exit(1)
    refs = registry.projects_referencing(current.name)
    if refs and not force:
        console.print(
            f"[red]连接「{current.name}」仍被项目引用：{', '.join(refs)}[/red]\n"
            "确认要删除请加 [green]--force[/green]（会同时从这些项目摘除引用）"
        )
        raise typer.Exit(1)
    tip = f"\n将同时从项目摘除引用：{', '.join(refs)}" if refs else ""
    if not yes and not typer.confirm(f"确定移出全局连接「{current.name}」？密码也会删除{tip}"):
        raise typer.Exit()
    _act(connections.remove_connection, current.name, force=force)
    if secrets.delete_global_secret(current.name):
        console.print(f"[green]已移出[/green] {current.name}  [dim]密码已从凭据管理器删除[/dim]")
    else:
        console.print(f"[green]已移出[/green] {current.name}")


@app.command("connection-copy-password")
def connection_copy_password(name: str = typer.Argument(..., help="连接名")):
    """复制全局连接密码到剪贴板。"""
    if not secrets.copy_global_secret(name):
        console.print(f"[red]连接「{name}」没有保存密码[/red]。设置：[green]csman connection-edit {name} --password[/green]")
        raise typer.Exit(1)
    console.print(f"[green]密码已复制到剪贴板[/green] {name}")


@app.command("project-connection-add")
def project_connection_add(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="全局连接名"),
):
    """让项目引用一个全局连接。"""
    p = _act(registry.attach_connection, project, name)
    c = p.get_connection(name)
    console.print(f"[green]已引用[/green] {p.name} → {c.name if c else name}")
    if c:
        _show_connection(c, p.name)


@app.command("project-connection-remove")
def project_connection_remove(
    project: str = typer.Argument(..., help="项目名"),
    name: str = typer.Argument(..., help="全局连接名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """取消项目对全局连接的引用（不删除全局连接）。"""
    p = _find_project(project)
    c = _get_connection_or_exit(p, name)
    if not yes and not typer.confirm(f"从项目 {p.name} 移出连接「{c.name}」？（不删除全局连接）"):
        raise typer.Exit()
    _act(registry.detach_connection, p.name, c.name)
    console.print(f"[green]已移出[/green] {p.name} → {c.name}")
