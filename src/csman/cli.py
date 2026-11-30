"""csman 命令行入口。"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Optional

import typer
from rich.console import Console
from rich.table import Table

from . import __version__, connections, editors, registry, runner  # secrets 各命令内懒导入（keyring 重）
from .config import CONFIG_FILE, ensure_config, load_config, save_config
from .models import Connection, Editor, OpenTarget, Project, Site, sort_projects

app = typer.Typer(add_completion=False, help="csman - 项目脚本与密码管理器")
secret_app = typer.Typer(help="密码管理（存 Windows 凭据管理器）")
app.add_typer(secret_app, name="secret")
config_app = typer.Typer(help="查看 / 修改全局配置")
app.add_typer(config_app, name="config")

console = Console()


def _config() -> dict:
    created = ensure_config()
    if created:
        console.print(f"[green]已生成默认配置[/green] {CONFIG_FILE}")
    return load_config()


def _act(fn, *args, **kwargs):
    """执行 registry / editors / runner 的写操作，ValueError 统一转红色报错退出。"""
    try:
        return fn(*args, **kwargs)
    except ValueError as e:
        console.print(f"[red]{e}[/red]")
        raise typer.Exit(1)


def _print_scripts(p: Project) -> None:
    for s in p.scripts:
        console.print(f"  [green]{s.name}[/green]  [dim]{s.cmd}[/dim]")


def _find_project(name: str) -> Project:
    projects = registry.load_projects()
    p = registry.find_project(projects, name)
    if p is None:
        console.print(f"[red]未注册项目「{name}」[/red]，当前注册表：")
        if projects:
            for p2 in projects:
                console.print(f"  - {p2.name}  [dim]({p2.path})[/dim]")
        else:
            console.print("  [dim]（空）[/dim]")
        console.print("添加项目：[green]csman project-add <名字> <路径>[/green]")
        raise typer.Exit(1)
    return p


def _print_help() -> None:
    console.print("[bold]csman[/bold] - 项目脚本与密码管理器")
    console.print("常用命令：")
    console.print("  [green]csman project-add <名字> <路径>[/green]     注册项目（名字唯一，手动添加）")
    console.print("  [green]csman project-rename <旧名> <新名>[/green]  重命名项目（密码一起迁移）")
    console.print("  [green]csman project-edit <项目>[/green]               修改项目信息（不带选项看当前配置）")
    console.print("  [green]csman project-remove <项目>[/green]         移出注册表")
    console.print("  [green]csman project-list[/green]                  列出已注册项目")
    console.print("  [green]csman run <项目> [脚本][/green]             新终端窗口运行脚本")
    console.print("  [green]csman ssh <项目> [--conn 连接名][/green]    快速 SSH 连接")
    console.print("  [green]csman connection-add <名字> <用户> <地址>[/green]    添加全局连接")
    console.print("  [green]csman connection-list[/green]               列出全局连接")
    console.print("  [green]csman connection-edit <名字>[/green]        修改全局连接（不带选项看当前配置）")
    console.print("  [green]csman connection-remove <名字>[/green]      移出全局连接（被引用时需 --force）")
    console.print("  [green]csman connection-copy-password <名字>[/green]  复制连接密码")
    console.print("  [green]csman project-connection-add <项目> <连接名>[/green]     项目引用连接")
    console.print("  [green]csman project-connection-remove <项目> <连接名>[/green]  项目取消引用")
    console.print("  [green]csman site <项目> [站点名][/green]               浏览器打开站点")
    console.print("  [green]csman site-add <项目> <名字> <网址>[/green]       添加站点（--desc 备注）")
    console.print("  [green]csman site-edit <项目> <名字>[/green]               修改站点（不带选项看当前配置）")
    console.print("  [green]csman site-remove <项目> <名字>[/green]             移出站点")
    console.print("  [green]csman open <项目> [打开方式][/green]           编辑器打开项目（不给名字时自动用默认）")
    console.print("  [green]csman open-add <项目> <名字>[/green]               添加打开方式（--editor 编辑器 --dir 目录）")
    console.print("  [green]csman open-edit <项目> <名字>[/green]               修改打开方式（不带选项看当前配置）")
    console.print("  [green]csman open-remove <项目> <名字>[/green]             移出打开方式")
    console.print("  [green]csman open-default <项目> [名字][/green]           设置项目默认打开方式（--clear 清除）")
    console.print("  [green]csman config editor [名字或路径][/green]      查看 / 设置默认编辑器")
    console.print("  [green]csman config show[/green]                  查看全部全局配置（--json）")
    console.print("  [green]csman editor-add <名字> <exe/lnk/文件夹>[/green]  注册编辑器（--default 设为默认）")
    console.print("  [green]csman editor-list[/green]                  列出已注册的编辑器")
    console.print("  [green]csman editor-edit <名字>[/green]               修改编辑器（不带选项看当前配置）")
    console.print("  [green]csman editor-remove <名字>[/green]             移出编辑器")
    console.print("  [green]csman secret set/copy <项目> <键>[/green]   录入 / 复制密码")
    console.print("  [green]csman help[/green]                          显示本帮助")
    console.print("  [green]csman gui[/green]                           打开图形界面")
    console.print("[dim]裸 csman 直接打开图形界面；命令总览用 csman help[/dim]")


@app.callback(invoke_without_command=True)
def _main(
    ctx: typer.Context,
    version: bool = typer.Option(False, "--version", "-V", help="显示版本"),
):
    if version:
        console.print(f"csman {__version__}")
        raise typer.Exit()
    if ctx.invoked_subcommand is None:
        _config()  # 确保默认配置文件存在
        try:
            from .gui import launch
        except ImportError as e:
            console.print(f"[red]GUI 依赖缺失：{e}[/red]")
            raise typer.Exit(1)
        launch()
        return


@app.command("help")
def help_cmd():
    """显示命令总览。"""
    _print_help()


@app.command("project-add")
def project_add(
    name: str = typer.Argument(..., help="项目名，必须唯一"),
    path: str = typer.Argument(..., help="项目目录路径"),
    group: str = typer.Option("", "--group", "-g", help="分组，如 工作 / 个人"),
    desc: str = typer.Option("", "--desc", "-d", help="描述"),
    default: Optional[str] = typer.Option(None, "--default", help="默认脚本（双击/裸 run 时执行）"),
):
    """注册项目到 ~/.csman/projects.yaml，用法：csman project-add <名字> <路径>。"""
    p = _act(registry.add_project, path, name=name, group=group, description=desc, default_script=default)
    console.print(f"[green]已注册[/green] {p.name} → {p.path}")
    if p.group:
        console.print(f"分组：{p.group}")
    if p.has_justfile:
        recipes = [s.name for s in p.scripts if s.source == "justfile"]
        console.print(f"justfile 脚本（{len(recipes)} 个）：{', '.join(recipes)}")
    else:
        console.print("[dim]未发现 justfile[/dim]")


@app.command("project-remove")
def project_remove(
    project: str = typer.Argument(..., help="项目名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """把项目移出注册表（不影响项目文件本身）。"""
    if not yes and not typer.confirm(f"确定移出 {project} ?"):
        raise typer.Exit()
    p = registry.remove_project(project)
    if p is None:
        console.print(f"[red]未注册项目「{project}」[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已移出[/green] {p.name}  [dim]（凭据管理器里的密码未删，可用 csman secret delete 清理）[/dim]")


@app.command("project-rename")
def project_rename(
    project: str = typer.Argument(..., help="现有项目名"),
    new_name: str = typer.Argument(..., help="新项目名，必须唯一"),
):
    """重命名项目（凭据管理器里的密码会一起迁移）。"""
    projects = registry.load_projects()
    p = registry.find_project(projects, project)
    if p is None:
        console.print(f"[red]未注册项目「{project}」[/red]")
        raise typer.Exit(1)
    keys = list(p.secrets)
    _act(registry.rename_project, project, new_name)
    from . import secrets

    moved = secrets.migrate_service(project, new_name, keys)
    console.print(f"[green]已重命名[/green] {project} → {new_name}")
    if moved:
        console.print(f"已迁移 {moved} 条密码到新名字下")


def _show_project(p: Project) -> None:
    console.print(f"[bold]{p.name}[/bold]" + (f" · {p.group}" if p.group else ""))
    if p.description:
        console.print(f"  描述：{p.description}")
    console.print(f"  路径：{p.path}")
    console.print(f"  默认脚本：{p.default_script or '-'}")
    scripts = ", ".join(s.name for s in p.scripts) or "-"
    console.print(f"  脚本：{scripts}")
    if p.opens:
        console.print(f"  打开方式：{', '.join(p.opens)}")
    if p.sites:
        sites = ", ".join(p.sites)
        console.print(f"  站点：{sites}")


@app.command("project-edit")
def project_edit(
    project: str = typer.Argument(..., help="现有项目名"),
    new_name: Optional[str] = typer.Option(None, "--name", help="新项目名（密码一起迁移）"),
    path: Optional[str] = typer.Option(None, "--path", help="修正项目目录位置"),
    group: Optional[str] = typer.Option(None, "--group", "-g", help="分组；传空字符串清除"),
    desc: Optional[str] = typer.Option(None, "--desc", "-d", help="描述；传空字符串清除"),
    default: Optional[str] = typer.Option(None, "--default", help="默认脚本；传空字符串清除"),
):
    """修改项目信息。不带任何 -- 选项时显示当前配置。"""
    p = _find_project(project)
    if all(v is None for v in (new_name, path, group, desc, default)):
        _show_project(p)
        return
    keys = list(p.secrets)
    p2 = _act(
        registry.update_project,
        project, new_name=new_name, path=path, group=group, description=desc, default_script=default,
    )
    if new_name and new_name != project:
        from . import secrets

        moved = secrets.migrate_service(project, new_name, keys)
        if moved:
            console.print(f"已迁移 {moved} 条密码到新名字下")
    console.print(f"[green]已更新[/green]")
    _show_project(p2)


def _project_json(p: Project) -> dict:
    """单项目序列化（实现在 models.Project.to_json_dict，CLI 与 GUI 共用）。"""
    return p.to_json_dict()


@app.command("project-list")
def project_list(
    json_output: bool = typer.Option(False, "--json", help="以 JSON 输出（供 GUI / 脚本调用）"),
):
    """列出所有已注册项目。"""
    ensure_config()
    projects = registry.load_projects()
    # 分组排序：config.groups 里的顺序优先，其余分组随后，未分组最后
    sort_projects(projects, list(load_config().get("groups") or []))

    if json_output:
        print(json.dumps([_project_json(p) for p in projects], ensure_ascii=False, indent=2))
        return

    if not projects:
        console.print("注册表是空的，先添加项目：")
        console.print("  [green]csman project-add <名字> <路径>[/green]")
        return

    table = Table(title=f"共 {len(projects)} 个项目")
    table.add_column("项目", style="cyan", no_wrap=True)
    table.add_column("分组")
    table.add_column("脚本", style="green")
    table.add_column("密钥", style="magenta")
    table.add_column("路径", style="dim", overflow="fold")
    for p in projects:
        if p.secrets:
            from . import secrets

            checks = secrets.check_secrets(p.name, list(p.secrets))
            sec = ", ".join(f"{k}{'✓' if ok else '✗'}" for k, ok in checks.items())
        else:
            sec = "-"
        scripts = ", ".join(s.name for s in p.scripts) or "-"
        path = str(p.path) if p.path.is_dir() else f"{p.path} [red](目录缺失)[/red]"
        table.add_row(p.name, p.group or "未分组", scripts, sec, path)
    console.print(table)


@app.command()
def run(
    project: str = typer.Argument(..., help="项目名"),
    script: Optional[str] = typer.Argument(None, help="脚本名，不给时用默认脚本"),
):
    """在新终端窗口里运行项目脚本。"""
    p = _find_project(project)
    sname = script or p.default_script
    if not sname:
        if len(p.scripts) == 1:
            sname = p.scripts[0].name
        else:
            console.print(f"项目 {p.name} 未指定 default_script（可用 --default 设置），可用脚本：")
            _print_scripts(p)
            raise typer.Exit(1)
    s = p.get_script(sname)
    if s is None:
        console.print(f"[red]脚本「{sname}」不存在[/red]，可用脚本：")
        _print_scripts(p)
        raise typer.Exit(1)
    cfg = _config()
    try:
        runner.run_in_terminal(p.path, s.cmd, cfg.get("terminal", "wt"))
    except OSError as e:
        console.print(f"[red]启动失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已在新窗口启动[/green] {s.cmd}  [dim]({p.path})[/dim]")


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
    port = f" -p {c.port}" if c.port else ""
    cfg = _config()
    from . import secrets

    password = secrets.get_global_secret(c.name)
    env = runner.ssh_askpass_env(password) if password else None
    runner.run_in_terminal(p.path, f"ssh{port} {target}", cfg.get("terminal", "wt"), extra_env=env)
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
    from . import secrets

    if secrets.cred_exists_global(c.name):
        console.print(
            f"  密码：已存凭据管理器  [dim]csman connection-copy-password {c.name}[/dim]"
        )
    else:
        console.print("  密码：未设置")
    if c.url:
        console.print(f"  URL：{c.url}")


# ---------- 全局连接 ----------


@app.command("connection-add")
def connection_add(
    name: str = typer.Argument(..., help="连接名，全局唯一"),
    user: str = typer.Argument("", help="登录用户"),
    address: str = typer.Argument(..., help="地址：host 或 host:port"),
    port: Optional[int] = typer.Option(None, "--port", "-p", help="端口（覆盖地址里带的端口）"),
    password: Optional[str] = typer.Option(None, "--password", help="密码（不给则隐藏输入，直接回车表示不存密码）"),
    url: str = typer.Option("", "--url", help="完整连接串（可选）"),
):
    """添加一条全局连接（密码存 Windows 凭据管理器，不落盘）。"""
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
        from . import secrets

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
    from . import secrets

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
        from . import secrets

        if password:
            secrets.set_global_secret(updated.name, password)
        else:
            secrets.delete_global_secret(updated.name)
    if renamed:
        from . import secrets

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
    from . import secrets

    if secrets.delete_global_secret(current.name):
        console.print(f"[green]已移出[/green] {current.name}  [dim]密码已从凭据管理器删除[/dim]")
    else:
        console.print(f"[green]已移出[/green] {current.name}")


@app.command("connection-copy-password")
def connection_copy_password(
    name: str = typer.Argument(..., help="连接名"),
):
    """复制全局连接密码到剪贴板。"""
    from . import secrets

    if not secrets.copy_global_secret(name):
        console.print(f"[red]连接「{name}」没有保存密码[/red]。设置：[green]csman connection-edit {name} --password[/green]")
        raise typer.Exit(1)
    console.print(f"[green]密码已复制到剪贴板[/green] {name}")


# ---------- 项目引用全局连接 ----------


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


def _show_site(p: Project, s: Site) -> None:
    console.print(f"[bold]{p.name}[/bold] · [cyan]{s.name}[/cyan]")
    console.print(f"  网址：{s.url}")
    if s.description:
        console.print(f"  描述：{s.description}")


def _get_site_or_exit(p: Project, name: str) -> Site:
    s = p.sites.get(name)
    if s is None:
        msg = f"[red]项目 {p.name} 没有站点「{name}」[/red]"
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
    name: Optional[str] = typer.Argument(None, help="站点名；不给则只有一个站点时直接打开"),
):
    """在浏览器里打开项目的站点。"""
    p = _find_project(project)
    if not p.sites:
        console.print(
            f"项目 {p.name} 还没有站点，添加：[green]csman site-add {p.name} <名字> <网址>[/green]"
        )
        raise typer.Exit(1)
    if name is None:
        if len(p.sites) == 1:
            name = next(iter(p.sites))
        else:
            console.print(f"项目 {p.name} 有多个站点，指定一个：")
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
    name: str = typer.Argument(..., help="站点名，项目内唯一，如 Jenkins"),
    url: str = typer.Argument(..., help="网址，如 http://192.168.1.5:8080"),
    desc: str = typer.Option("", "--desc", "-d", help="描述"),
):
    """给项目添加一个站点（csman site 一键浏览器打开）。"""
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
    name: str = typer.Argument(..., help="站点名"),
    url: Optional[str] = typer.Option(None, "--url", help="新网址"),
    desc: Optional[str] = typer.Option(None, "--desc", "-d", help="描述；传空字符串清除"),
):
    """修改站点。不带任何 -- 选项时显示当前配置。"""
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
    name: str = typer.Argument(..., help="站点名"),
    yes: bool = typer.Option(False, "--yes", "-y"),
):
    """移出一个站点。"""
    p = _find_project(project)
    s = _get_site_or_exit(p, name)
    if not yes and not typer.confirm(f"确定移出站点 {p.name}/{s.name} ?"):
        raise typer.Exit()
    registry.remove_site(p.name, s.name)
    console.print(f"[green]已移出[/green] {p.name}/{s.name}")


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


@app.command()
def gui():
    """打开图形界面。"""
    try:
        from .gui import launch
    except ImportError as e:
        console.print(f"[red]GUI 依赖缺失：{e}[/red]（先安装 customtkinter）")
        raise typer.Exit(1)
    launch()


@secret_app.command("set")
def secret_set(
    project: str = typer.Argument(..., help="项目名（凭据管理器里的标识）"),
    key: str = typer.Argument(..., help="密钥名，如 db_password"),
    value: Optional[str] = typer.Option(None, "--value", help="直接传值（默认隐藏输入）"),
):
    """保存密码到 Windows 凭据管理器。"""
    if value is None:
        value = typer.prompt(f"输入 {project}/{key} 的值", hide_input=True)
    from . import secrets

    secrets.set_secret(project, key, value)
    console.print(f"[green]已保存[/green] {project}/{key}")


@secret_app.command("get")
def secret_get(
    project: str = typer.Argument(..., help="项目名"),
    key: str = typer.Argument(..., help="密钥名"),
):
    """在终端里显示密码（谨慎使用）。"""
    from . import secrets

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
    from . import secrets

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
    from . import secrets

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
    from . import secrets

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
