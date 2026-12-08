"""csman 命令行入口：组装各命令模块，保留 help / gui。

具体命令按业务拆在 cli/ 包内，导入即注册；共享助手在 base.py。
"""

from __future__ import annotations

import typer

from .. import __version__
from .base import _config, app, console
from .config import config_app
from .secret import secret_app

app.add_typer(secret_app, name="secret")
app.add_typer(config_app, name="config")

from . import (  # noqa: E402,F401  导入即向 app 注册命令
    backup,
    connection,
    database,
    editor,
    health,
    open,
    project,
    site,
    tunnel,
)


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
    console.print("  [green]csman site <项目> [链接名][/green]               浏览器打开链接")
    console.print("  [green]csman site-add <项目> <名字> <网址>[/green]       添加链接（--desc 备注）")
    console.print("  [green]csman site-edit <项目> <名字>[/green]               修改链接（不带选项看当前配置）")
    console.print("  [green]csman site-remove <项目> <名字>[/green]             移出链接")
    console.print("  [green]csman tunnel-add <项目> <名字> --config <路径>[/green]  登记 frpc 配置")
    console.print("  [green]csman tunnel-remove <项目> <名字>[/green]         移出隧道")
    console.print("  [green]csman tunnel-start <项目> <名字>[/green]          新终端窗口启动 frpc")
    console.print("  [green]csman db-add <项目> <名字>[/green]                  添加数据库备忘（--kind --host --port --database --user）")
    console.print("  [green]csman db-list <项目>[/green]                        查看项目的数据库备忘")
    console.print("  [green]csman db-edit <项目> <名字>[/green]                 修改数据库备忘（不带选项看当前配置）")
    console.print("  [green]csman db-remove <项目> <名字>[/green]               移出数据库备忘（密码一起删）")
    console.print("  [green]csman db-copy-password <项目> <名字>[/green]        复制数据库密码")
    console.print("  [green]csman db-copy-address <项目> <名字>[/green]         复制 host:port/库名")
    console.print("  [green]csman open <项目> [打开方式][/green]           编辑器打开项目（不给名字时自动用默认）")
    console.print("  [green]csman open-add <项目> <名字>[/green]               添加打开方式（--editor 编辑器 --dir 目录）")
    console.print("  [green]csman open-edit <项目> <名字>[/green]               修改打开方式（不带选项看当前配置）")
    console.print("  [green]csman open-remove <项目> <名字>[/green]             移出打开方式")
    console.print("  [green]csman open-default <项目> [名字][/green]           设置项目默认打开方式（--clear 清除）")
    console.print("  [green]csman config editor [名字或路径][/green]      查看 / 设置默认编辑器")
    console.print("  [green]csman config terminal [终端名][/green]        查看 / 设置新终端类型")
    console.print("  [green]csman config show[/green]                  查看全部全局配置（--json）")
    console.print("  [green]csman editor-add <名字> <exe/lnk/文件夹>[/green]  注册编辑器（--default 设为默认）")
    console.print("  [green]csman editor-list[/green]                  列出已注册的编辑器")
    console.print("  [green]csman editor-edit <名字>[/green]               修改编辑器（不带选项看当前配置）")
    console.print("  [green]csman editor-remove <名字>[/green]             移出编辑器")
    console.print("  [green]csman secret set/copy <项目> <键>[/green]   录入 / 复制密码")
    console.print("  [green]csman backup [-o 路径][/green]              导出加密备份（含密码，--hint 口令提示）")
    console.print("  [green]csman backup-info <文件>[/green]            查看备份信息（不需要口令）")
    console.print("  [green]csman restore <文件>[/green]                从备份恢复（覆盖前自动留底）")
    console.print("  [green]csman doctor [项目][/green]                 项目体检（目录 / 编辑器 / 打开方式是否失效）")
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
            from ..gui import launch
        except ImportError as e:
            console.print(f"[red]GUI 依赖缺失：{e}[/red]")
            raise typer.Exit(1)
        launch()
        return


@app.command("help")
def help_cmd():
    """显示命令总览。"""
    _print_help()


@app.command()
def gui():
    """打开图形界面。"""
    try:
        from ..gui import launch
    except ImportError as e:
        console.print(f"[red]GUI 依赖缺失：{e}[/red]（先安装 customtkinter）")
        raise typer.Exit(1)
    launch()
