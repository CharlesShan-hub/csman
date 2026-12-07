"""csman 数据模型。"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional


def sort_projects(projects: list["Project"], group_order: list[str]) -> None:
    """按分组排序（原地）：config.groups 里的顺序优先，其余分组随后，未分组最后。

    CLI 的 project-list 和 GUI 直读共用，保证两边展示顺序一致。
    """
    order = {g: i for i, g in enumerate(group_order)}

    def sort_key(p: "Project"):
        if p.group and p.group in order:
            return (0, order[p.group], p.name.lower())
        if p.group:
            return (1, 0, p.name.lower())
        return (2, 0, p.name.lower())

    projects.sort(key=sort_key)


def group_order(projects: list["Project"]) -> list[str]:
    """项目里实际存在的分组，按 sort_projects 之后的展示顺序排列（未分组除外）。

    供分组排序的 GUI 设置页与 CLI 共用：先出现的分组就是侧栏里先显示的分组。
    """
    order: list[str] = []
    for p in projects:
        if p.group and p.group not in order:
            order.append(p.group)
    return order


@dataclass
class Script:
    """一条可执行脚本，来源可以是 justfile 或 project.yaml。"""

    name: str
    cmd: str
    source: str = "yaml"  # "justfile" | "yaml"
    description: str = ""


@dataclass
class Connection:
    """一条连接信息（数据库 / SSH / 自定义）。"""

    name: str
    host: str = ""
    port: Optional[int] = None
    user: str = ""
    url: str = ""  # 可选：完整连接串

    def to_json_dict(self, has_password: bool = False) -> dict:
        return {
            "name": self.name,
            "host": self.host,
            "port": self.port,
            "user": self.user,
            "url": self.url,
            "has_password": has_password,
        }


@dataclass
class Secret:
    """密码条目。yaml 里只存键名和备注，真实值存系统凭据管理器。"""

    key: str
    description: str = ""
    has_value: bool = False  # 由 secrets 层检查后填充


@dataclass
class Editor:
    """一个注册的编辑器/IDE。"""

    name: str
    path: str  # 可执行文件完整路径
    args: str = ""  # 启动附加参数，空格分隔


@dataclass
class Site:
    """一个项目相关的链接（网页、Git 仓库、文档等，csman site 在浏览器打开）。"""

    name: str
    url: str
    description: str = ""


@dataclass
class Tunnel:
    """一条隧道：登记 frpc 配置文件，csman tunnel 一键在新终端启动。"""

    name: str
    config: str  # frpc 配置文件路径，相对项目目录或绝对路径


@dataclass
class Database:
    """一条数据库备忘（不连库，只记录地址 / 账号 / 备注）。

    密码不落盘，存凭据管理器 csman/<项目> 的 db:<名字> 下。
    """

    name: str
    kind: str = ""
    host: str = ""
    port: Optional[int] = None
    database: str = ""  # 库名
    username: str = ""
    note: str = ""

    def address(self) -> str:
        """host:port/库名，用于展示和复制。"""
        text = self.host
        if self.port:
            text = f"{text}:{self.port}"
        if self.database:
            text = f"{text}/{self.database}"
        return text

    def to_json_dict(self, has_password: bool = False) -> dict:
        return {
            "name": self.name,
            "kind": self.kind,
            "host": self.host,
            "port": self.port,
            "database": self.database,
            "username": self.username,
            "note": self.note,
            "address": self.address(),
            "has_password": has_password,
        }


@dataclass
class OpenTarget:
    """项目的一个「打开方式」：用哪个编辑器打开哪个目录。

    editor 为空 = 用全局默认编辑器；dir 为空 = 项目根目录。
    dir 支持相对项目路径（如 backend）或绝对路径。
    """

    name: str
    editor: str = ""
    dir: str = ""


@dataclass
class Project:
    """一个工程项目。"""

    name: str
    path: Path
    group: str = ""
    description: str = ""
    # 侧栏头像图标（assets/icons 里的名字）；空 = 彩色首字母头像
    icon: str = ""
    # 头像底色 #RRGGBB；空 = 按项目名自动取色
    color: str = ""
    default_script: Optional[str] = None
    # GUI 里被隐藏的脚本名：只是不显示，csman run 仍然可以运行
    hidden_scripts: list[str] = field(default_factory=list)
    # 脚本备注：脚本名 → 说明，GUI 悬浮时显示在底部状态栏
    script_notes: dict[str, str] = field(default_factory=dict)
    scripts: list[Script] = field(default_factory=list)
    connections: dict[str, Connection] = field(default_factory=dict)
    opens: dict[str, OpenTarget] = field(default_factory=dict)
    default_open: str = ""  # 项目默认打开方式的名字；空 = 按回退规则选
    sites: dict[str, Site] = field(default_factory=dict)
    tunnels: dict[str, Tunnel] = field(default_factory=dict)
    databases: dict[str, Database] = field(default_factory=dict)
    secrets: dict[str, Secret] = field(default_factory=dict)
    has_project_yaml: bool = False
    has_justfile: bool = False

    def get_script(self, name: str) -> Optional[Script]:
        for s in self.scripts:
            if s.name == name:
                return s
        return None

    def get_connection(self, name: str) -> Optional[Connection]:
        key = name.lower()
        for c in self.connections.values():
            if c.name.lower() == key:
                return c
        return None

    def to_json_dict(self) -> dict:
        """project-list --json 的单项目序列化（CLI 输出与 GUI 直读共用，结构必须一致）。"""
        from . import secrets  # 懒导入；secrets 顶层已无 keyring，很轻

        return {
            "name": self.name,
            "path": str(self.path),
            "group": self.group,
            "description": self.description,
            "icon": self.icon,
            "color": self.color,
            "default_script": self.default_script,
            "scripts": [
                {
                    "name": s.name,
                    "cmd": s.cmd,
                    "source": s.source,
                    "description": s.description,
                    "hidden": s.name in self.hidden_scripts,
                }
                for s in self.scripts
            ],
            "connections": [
                c.to_json_dict(secrets.cred_exists_global(c.name))
                for c in self.connections.values()
            ],
            "opens": [{"name": t.name, "editor": t.editor, "dir": t.dir} for t in self.opens.values()],
            "default_open": self.default_open,
            "sites": [
                {"name": s.name, "url": s.url, "description": s.description}
                for s in self.sites.values()
            ],
            "tunnels": [
                {"name": t.name, "config": t.config}
                for t in self.tunnels.values()
            ],
            "databases": [
                d.to_json_dict(secrets.cred_exists(self.name, secrets.db_key(d.name)))
                for d in self.databases.values()
            ],
            "secrets": {
                k: {
                    "description": s.description,
                    "has_value": secrets.cred_exists(self.name, k),
                }
                for k, s in self.secrets.items()
            },
        }
