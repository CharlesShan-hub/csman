"""全局连接注册表：~/.csman/connections.yaml。

连接是跨项目复用的资源，项目里只保存连接名；密码统一存
Windows 凭据管理器的 csman/_connections 服务下（用户名 = 连接名）。
"""

from __future__ import annotations

from typing import Optional

import yaml

from .config import CONFIG_DIR
from .models import Connection
from .storage import atomic_write_text

CONNECTIONS_FILE = CONFIG_DIR / "connections.yaml"


# ---------- 读写 ----------


def load_connections() -> dict[str, Connection]:
    if not CONNECTIONS_FILE.exists():
        return {}
    try:
        data = yaml.safe_load(CONNECTIONS_FILE.read_text(encoding="utf-8")) or {}
    except yaml.YAMLError as e:
        raise ValueError(f"connections.yaml 解析失败：{e}") from e
    raw = data.get("connections") or {}
    result: dict[str, Connection] = {}
    for name, val in raw.items():
        val = val or {}
        result[str(name)] = Connection(
            name=str(name),
            host=str(val.get("host", "")),
            port=val.get("port"),
            user=str(val.get("user", "")),
            url=str(val.get("url", "")),
        )
    return result


def save_connections(conns: dict[str, Connection]) -> None:
    data: dict[str, dict] = {"connections": {}}
    for c in conns.values():
        item: dict = {}
        if c.host:
            item["host"] = c.host
        if c.port:
            item["port"] = c.port
        if c.user:
            item["user"] = c.user
        if c.url:
            item["url"] = c.url
        data["connections"][c.name] = item
    atomic_write_text(
        CONNECTIONS_FILE, yaml.safe_dump(data, allow_unicode=True, sort_keys=False)
    )


# ---------- 查询 ----------


def find_connection(
    conns: dict[str, Connection] | str, name: Optional[str] = None
) -> Optional[Connection]:
    """按名字查连接（大小写不敏感）。只传 name 时自动读取注册表。"""
    if name is None:
        name = conns
        conns = load_connections()
    key = str(name).lower()
    for c in conns.values():
        if c.name.lower() == key:
            return c
    return None


# ---------- 增删改 ----------


def add_connection(conn: Connection) -> Connection:
    name = conn.name.strip()
    if not name:
        raise ValueError("连接名不能为空")
    if not conn.host.strip():
        raise ValueError("地址不能为空")
    conns = load_connections()
    if find_connection(conns, name):
        raise ValueError(f"连接名已存在：{name}")
    conn.name = name
    conns[name] = conn
    save_connections(conns)
    return conn


def update_connection(old_name: str, conn: Connection) -> Connection:
    """用 conn 的完整字段覆盖旧连接；conn.name 与 old_name 不同即重命名。"""
    conns = load_connections()
    current = find_connection(conns, old_name)
    if current is None:
        raise ValueError(f"没有连接：{old_name}")

    new_name = conn.name.strip()
    if not new_name:
        raise ValueError("连接名不能为空")
    if not conn.host.strip():
        raise ValueError("地址不能为空")

    renamed = new_name.lower() != current.name.lower()
    if renamed and find_connection(conns, new_name):
        raise ValueError(f"连接名已存在：{new_name}")

    if renamed:
        from . import registry

        old_refs = set(registry.projects_referencing(current.name))
        new_refs = set(registry.projects_referencing(new_name))
        conflicts = old_refs & new_refs
        if conflicts:
            raise ValueError(
                f"这些项目同时引用了新旧连接名，无法重命名：{', '.join(sorted(conflicts))}"
            )

    old_key = current.name
    conn.name = new_name
    conns.pop(old_key)
    conns[new_name] = conn
    save_connections(conns)

    if renamed:
        from . import registry

        registry.rename_connection_refs(old_key, new_name)
    return conn


def remove_connection(name: str, force: bool = False) -> Connection:
    conns = load_connections()
    current = find_connection(conns, name)
    if current is None:
        raise ValueError(f"没有连接：{name}")

    from . import registry

    refs = registry.projects_referencing(current.name)
    if refs and not force:
        raise ValueError(
            f"连接「{current.name}」仍被项目引用：{', '.join(refs)}；"
            "确认要移除请加 --force（会同时从这些项目摘除引用）"
        )
    if refs:
        registry.detach_connection_from_all(current.name)

    conns.pop(current.name)
    save_connections(conns)
    return current
