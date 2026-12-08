"""项目相关命令：注册 / 修改 / 列表 / 运行脚本。"""

from __future__ import annotations

import json
from typing import Optional

import typer
from rich.table import Table

from .. import registry, runner, secrets
from .base import _act, _config, _find_project, _print_scripts, app, console
from ..models import Project, sort_projects


@app.command("project-add")
def project_add(
    name: str = typer.Argument(..., help="项目名，必须唯一"),
    path: str = typer.Argument(..., help="项目目录路径"),
    group: str = typer.Option("", "--group", "-g", help="分组，如 工作 / 个人"),
    desc: str = typer.Option("", "--desc", "-d", help="描述"),
    default: Optional[str] = typer.Option(None, "--default", help="默认脚本（双击/裸 run 时执行）"),
    icon: str = typer.Option("", "--icon", help="侧栏图标名（如 folder / code / rocket）；不给则用彩色首字母"),
    color: str = typer.Option("", "--color", help="头像底色 #RRGGBB；不给则按项目名自动取色"),
):
    """注册项目到 ~/.csman/projects.yaml，用法：csman project-add <名字> <路径>。"""
    p = _act(
        registry.add_project, path, name=name, group=group, description=desc,
        default_script=default, icon=icon, color=color,
    )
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
    keys = list(p.secrets) + [secrets.db_key(n) for n in p.databases]
    _act(registry.rename_project, project, new_name)
    moved = secrets.migrate_service(project, new_name, keys)
    console.print(f"[green]已重命名[/green] {project} → {new_name}")
    if moved:
        console.print(f"已迁移 {moved} 条密码到新名字下")


def _show_project(p: Project) -> None:
    console.print(f"[bold]{p.name}[/bold]" + (f" · {p.group}" if p.group else ""))
    if p.description:
        console.print(f"  描述：{p.description}")
    if p.icon:
        console.print(f"  图标：{p.icon}")
    if p.color:
        console.print(f"  颜色：{p.color}")
    console.print(f"  路径：{p.path}")
    console.print(f"  默认脚本：{p.default_script or '-'}")
    scripts = ", ".join(s.name for s in p.scripts) or "-"
    console.print(f"  脚本：{scripts}")
    if p.opens:
        console.print(f"  打开方式：{', '.join(p.opens)}")
    if p.sites:
        sites = ", ".join(p.sites)
        console.print(f"  链接：{sites}")
    if p.databases:
        dbs = ", ".join(f"{n}({d.kind})" if d.kind else n for n, d in p.databases.items())
        console.print(f"  数据库：{dbs}")


@app.command("project-edit")
def project_edit(
    project: str = typer.Argument(..., help="现有项目名"),
    new_name: Optional[str] = typer.Option(None, "--name", help="新项目名（密码一起迁移）"),
    path: Optional[str] = typer.Option(None, "--path", help="修正项目目录位置"),
    group: Optional[str] = typer.Option(None, "--group", "-g", help="分组；传空字符串清除"),
    desc: Optional[str] = typer.Option(None, "--desc", "-d", help="描述；传空字符串清除"),
    default: Optional[str] = typer.Option(None, "--default", help="默认脚本；传空字符串清除"),
    icon: Optional[str] = typer.Option(None, "--icon", help="侧栏图标名；传空字符串恢复彩色首字母"),
    color: Optional[str] = typer.Option(None, "--color", help="头像底色 #RRGGBB；传空字符串恢复自动取色"),
):
    """修改项目信息。不带任何 -- 选项时显示当前配置。"""
    p = _find_project(project)
    if all(v is None for v in (new_name, path, group, desc, default, icon, color)):
        _show_project(p)
        return
    keys = list(p.secrets) + [secrets.db_key(n) for n in p.databases]
    p2 = _act(
        registry.update_project,
        project, new_name=new_name, path=path, group=group, description=desc,
        default_script=default, icon=icon, color=color,
    )
    if new_name and new_name != project:
        moved = secrets.migrate_service(project, new_name, keys)
        if moved:
            console.print(f"已迁移 {moved} 条密码到新名字下")
    console.print(f"[green]已更新[/green]")
    _show_project(p2)


@app.command("project-list")
def project_list(
    json_output: bool = typer.Option(False, "--json", help="以 JSON 输出（供 GUI / 脚本调用）"),
):
    """列出所有已注册项目。"""
    cfg = _config()  # 确保默认配置文件存在
    projects = registry.load_projects()
    sort_projects(projects, list(cfg.get("groups") or []))

    if json_output:
        print(json.dumps([p.to_json_dict() for p in projects], ensure_ascii=False, indent=2))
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
        runner.run_in_terminal(
            p.path, s.cmd, runner.terminal_from_config(cfg)
        )
    except OSError as e:
        console.print(f"[red]启动失败：{e}[/red]")
        raise typer.Exit(1)
    console.print(f"[green]已在新窗口启动[/green] {s.cmd}  [dim]({p.path})[/dim]")


@app.command("script-hide")
def script_hide(
    project: str = typer.Argument(..., help="项目名"),
    script: str = typer.Argument(..., help="脚本名"),
):
    """在 GUI 中隐藏脚本（只影响显示，csman run 仍可运行）。"""
    _act(registry.set_script_hidden, project, script, True)
    console.print(f"[green]已隐藏[/green] 脚本 {script}  [dim]（csman run 仍可运行）[/dim]")


@app.command("script-show")
def script_show(
    project: str = typer.Argument(..., help="项目名"),
    script: str = typer.Argument(..., help="脚本名"),
):
    """取消隐藏脚本。"""
    _act(registry.set_script_hidden, project, script, False)
    console.print(f"[green]已取消隐藏[/green] 脚本 {script}")


@app.command("script-note")
def script_note(
    project: str = typer.Argument(..., help="项目名"),
    script: str = typer.Argument(..., help="脚本名"),
    text: str | None = typer.Option(None, "--text", "-t", help="备注内容；省略则查看当前备注"),
    clear: bool = typer.Option(False, "--clear", help="清除备注"),
):
    """查看 / 设置脚本备注（GUI 里悬浮脚本时显示在底部状态栏）。"""
    if clear:
        _act(registry.set_script_note, project, script, "")
        console.print(f"[green]已清除备注[/green] 脚本 {script}")
        return
    if text is None:
        p = next(
            (x for x in registry.load_projects() if x.name.lower() == project.lower()),
            None,
        )
        if p is None:
            console.print(f"[red]未注册项目：{project}[/red]")
            raise typer.Exit(1)
        s = p.get_script(script)
        if s is None:
            console.print(f"[red]脚本「{script}」不存在[/red]，可用脚本：")
            _print_scripts(p)
            raise typer.Exit(1)
        console.print(f"[bold]{s.name}[/bold]  {s.description or '[dim]（无备注）[/dim]'}")
        return
    _act(registry.set_script_note, project, script, text)
    console.print(f"[green]已保存备注[/green] 脚本 {script}")
