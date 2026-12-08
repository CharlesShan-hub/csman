"""项目注册表：~/.csman/projects.yaml，手动增删改查的唯一数据源。

不自动扫描目录。项目通过 `csman add <路径>` 注册；
注册后 csman 会读取该项目的 justfile 提取 recipes，与注册表里的额外脚本合并。
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import Optional

import yaml

from . import assets, connections, justfile
from .config import CONFIG_DIR
from .models import Connection, Database, OpenTarget, Project, Script, Secret, Site, Tunnel
from .storage import atomic_write_text

PROJECTS_FILE = CONFIG_DIR / "projects.yaml"

_HEX_COLOR = re.compile(r"^#[0-9a-fA-F]{6}$")


def _clean_color(value: str | None) -> str:
    """头像颜色：空 = 自动；否则只接受 #RRGGBB，统一存大写。"""
    color = (value or "").strip()
    if not color:
        return ""
    if not _HEX_COLOR.match(color):
        raise ValueError(f"颜色格式应为 #RRGGBB：{color}")
    return color.upper()


def _entry_to_project(
    entry: dict, global_conns: Optional[dict[str, Connection]] = None
) -> Project:
    path = Path(str(entry.get("path", ""))).expanduser()
    scripts: list[Script] = []
    jf = justfile.find_justfile(path) if path.is_dir() else None
    if jf is not None:
        for r in justfile.parse_recipes(jf):
            scripts.append(Script(name=r, cmd=f"just {r}", source="justfile"))
    for sname, sval in (entry.get("scripts") or {}).items():
        if isinstance(sval, dict):
            scripts.append(
                Script(
                    name=str(sname),
                    cmd=str(sval.get("cmd", "")),
                    source="yaml",
                    description=str(sval.get("description", "")),
                )
            )
        else:
            scripts.append(Script(name=str(sname), cmd=str(sval), source="yaml"))

    # 脚本备注单独一张表：justfile 脚本每次现解析，不能写进 scripts:
    notes = {
        str(k): str(v) for k, v in (entry.get("script_notes") or {}).items() if v
    }
    for s in scripts:
        if s.name in notes:
            s.description = notes[s.name]

    if global_conns is None:
        global_conns = connections.load_connections()
    resolved: dict[str, Connection] = {}
    for ref in entry.get("connections") or []:
        c = connections.find_connection(global_conns, str(ref))
        if c is not None:
            resolved[c.name] = c

    secs: dict[str, Secret] = {}
    for k, v in (entry.get("secrets") or {}).items():
        secs[str(k)] = Secret(key=str(k), description=v if isinstance(v, str) else "")

    # 打开方式支持两种写法：`名字: 目录` 或 `名字: {editor: ..., dir: ...}`
    opens: dict[str, OpenTarget] = {}
    for oname, oval in (entry.get("opens") or {}).items():
        if isinstance(oval, dict):
            opens[str(oname)] = OpenTarget(
                name=str(oname),
                editor=str(oval.get("editor", "")),
                dir=str(oval.get("dir", "")),
            )
        else:
            opens[str(oname)] = OpenTarget(name=str(oname), dir=str(oval))

    # 链接支持两种写法：`名字: 网址` 或 `名字: {url: ..., description: ...}`
    sites: dict[str, Site] = {}
    for sname, sval in (entry.get("sites") or {}).items():
        if isinstance(sval, dict):
            sites[str(sname)] = Site(
                name=str(sname),
                url=str(sval.get("url", "")),
                description=str(sval.get("description", "")),
            )
        else:
            sites[str(sname)] = Site(name=str(sname), url=str(sval))

    # 隧道支持两种写法：`名字: 配置路径` 或 `名字: {config: ...}`
    tunnels: dict[str, Tunnel] = {}
    raw_tunnels = entry.get("tunnels")
    if isinstance(raw_tunnels, dict):
        for tname, tval in raw_tunnels.items():
            if isinstance(tval, dict):
                config = tval.get("config")
                if config is None or not str(config).strip():
                    continue
                tunnels[str(tname)] = Tunnel(name=str(tname), config=str(config))
            elif isinstance(tval, str) and tval.strip():
                tunnels[str(tname)] = Tunnel(name=str(tname), config=tval)

    # 数据库备忘：名字 → {kind, host, port, database, username, note}
    databases: dict[str, Database] = {}
    for dname, dval in (entry.get("databases") or {}).items():
        if not isinstance(dval, dict):
            continue
        try:
            port = int(dval["port"]) if dval.get("port") else None
        except (TypeError, ValueError):
            port = None
        databases[str(dname)] = Database(
            name=str(dname),
            kind=str(dval.get("kind", "")),
            host=str(dval.get("host", "")),
            port=port,
            database=str(dval.get("database", "")),
            username=str(dval.get("username", "")),
            note=str(dval.get("note", "")),
        )

    return Project(
        name=str(entry.get("name") or path.name),
        path=path,
        group=str(entry.get("group") or ""),
        description=str(entry.get("description") or ""),
        icon=str(entry.get("icon") or ""),
        color=str(entry.get("color") or ""),
        default_script=entry.get("default_script"),
        hidden_scripts=[str(n) for n in (entry.get("hidden_scripts") or [])],
        script_notes=notes,
        scripts=scripts,
        connections=resolved,
        secrets=secs,
        opens=opens,
        default_open=str(entry.get("default_open", "")),
        sites=sites,
        tunnels=tunnels,
        databases=databases,
        has_project_yaml=False,
        has_justfile=jf is not None,
    )


def _project_to_entry(p: Project) -> dict:
    entry: dict = {"name": p.name, "path": str(p.path)}
    if p.group:
        entry["group"] = p.group
    if p.description:
        entry["description"] = p.description
    if p.icon:
        entry["icon"] = p.icon
    if p.color:
        entry["color"] = p.color
    if p.default_script:
        entry["default_script"] = p.default_script

    # 只保留仍然存在的脚本名，避免 justfile 删掉 recipe 后留下脏数据
    hidden = [n for n in p.hidden_scripts if p.get_script(n) is not None]
    if hidden:
        entry["hidden_scripts"] = hidden

    notes = {
        n: t for n, t in p.script_notes.items() if t and p.get_script(n) is not None
    }
    if notes:
        entry["script_notes"] = notes

    refs = list(p.connections)
    if refs:
        entry["connections"] = refs

    secs = {k: (s.description or "") for k, s in p.secrets.items()}
    if secs:
        entry["secrets"] = secs

    open_entries = {}
    for t in p.opens.values():
        # 只指定目录时存纯字符串，yaml 更干净
        if t.editor:
            open_entries[t.name] = {"editor": t.editor, "dir": t.dir}
        else:
            open_entries[t.name] = t.dir
    if open_entries:
        entry["opens"] = open_entries
    if p.default_open:
        entry["default_open"] = p.default_open

    site_entries = {}
    for s in p.sites.values():
        # 无描述存纯字符串，yaml 更干净
        if s.description:
            site_entries[s.name] = {"url": s.url, "description": s.description}
        else:
            site_entries[s.name] = s.url
    if site_entries:
        entry["sites"] = site_entries

    tunnel_entries = {t.name: t.config for t in p.tunnels.values()}
    if tunnel_entries:
        entry["tunnels"] = tunnel_entries

    db_entries = {}
    for d in p.databases.values():
        item = {}
        for key in ("kind", "host", "database", "username", "note"):
            value = getattr(d, key)
            if value:
                item[key] = value
        if d.port:
            item["port"] = d.port
        db_entries[d.name] = item
    if db_entries:
        entry["databases"] = db_entries

    extra = {}
    for s in p.scripts:
        if s.source == "yaml":
            item = {"cmd": s.cmd}
            if s.description:
                item["description"] = s.description
            extra[s.name] = item
    if extra:
        entry["scripts"] = extra

    return entry


def load_projects() -> list[Project]:
    if not PROJECTS_FILE.exists():
        return []
    with PROJECTS_FILE.open("r", encoding="utf-8") as f:
        data = yaml.safe_load(f) or {}
    entries = data.get("projects") or []
    global_conns = connections.load_connections()
    return [
        _entry_to_project(e, global_conns) for e in entries if e and e.get("path")
    ]


def save_projects(projects: list[Project]) -> None:
    atomic_write_text(
        PROJECTS_FILE,
        yaml.safe_dump(
            {"projects": [_project_to_entry(p) for p in projects]},
            allow_unicode=True,
            sort_keys=False,
        ),
    )


def find_project(projects: list[Project], name: str) -> Optional[Project]:
    for p in projects:
        if p.name.lower() == name.lower():
            return p
    return None


# ---------- 项目内命名条目的通用增删改（连接 / 链接 / 打开方式同构） ----------
# 结构完全一样：load → 找项目 → 校验 → 改映射 → save，只有字段名和报错名词不同。


_NOUNS = {"sites": "链接", "opens": "打开方式", "databases": "数据库", "tunnels": "隧道"}


def _require_project(projects: list[Project], name: str) -> Project:
    p = find_project(projects, name)
    if p is None:
        raise ValueError(f"未注册项目：{name}")
    return p


def _add_named(project: str, attr: str, item) -> Project:
    noun = _NOUNS[attr]
    projects = load_projects()
    p = _require_project(projects, project)
    bag = getattr(p, attr)
    if item.name in bag:
        raise ValueError(f"{noun}名已存在：{item.name}（现有：{', '.join(bag) or '无'}）")
    bag[item.name] = item
    save_projects(projects)
    return p


def _update_named(project: str, attr: str, name: str, fields: dict):
    noun = _NOUNS[attr]
    projects = load_projects()
    p = _require_project(projects, project)
    obj = getattr(p, attr).get(name)
    if obj is None:
        raise ValueError(f"项目 {p.name} 没有{noun}「{name}」")
    for k, v in fields.items():
        setattr(obj, k, v)
    save_projects(projects)
    return obj


def _remove_named(project: str, attr: str, name: str):
    noun = _NOUNS[attr]
    projects = load_projects()
    p = _require_project(projects, project)
    obj = getattr(p, attr).pop(name, None)
    if obj is None:
        raise ValueError(f"项目 {p.name} 没有{noun}「{name}」")
    save_projects(projects)
    return obj


def set_script_hidden(project: str, script: str, hidden: bool) -> Project:
    """隐藏 / 取消隐藏脚本（只影响 GUI 显示，csman run 仍可运行）。"""
    projects = load_projects()
    p = _require_project(projects, project)
    if p.get_script(script) is None:
        raise ValueError(f"项目 {p.name} 没有脚本「{script}」")
    names = set(p.hidden_scripts)
    if hidden:
        names.add(script)
    else:
        names.discard(script)
    # 按脚本顺序保存，yaml 稳定
    p.hidden_scripts = [s.name for s in p.scripts if s.name in names]
    save_projects(projects)
    return p


def set_script_note(project: str, script: str, note: str) -> Project:
    """设置脚本备注；传空字符串表示清除。"""
    projects = load_projects()
    p = _require_project(projects, project)
    s = p.get_script(script)
    if s is None:
        raise ValueError(f"项目 {p.name} 没有脚本「{script}」")
    note = note.strip()
    if note:
        p.script_notes[script] = note
    else:
        p.script_notes.pop(script, None)
    s.description = note
    # 按脚本顺序保存，yaml 稳定
    p.script_notes = {
        x.name: p.script_notes[x.name]
        for x in p.scripts
        if x.name in p.script_notes
    }
    save_projects(projects)
    return p


def add_project(
    path: str,
    name: str,
    group: str = "",
    description: str = "",
    default_script: Optional[str] = None,
    icon: str = "",
    color: str = "",
) -> Project:
    """注册一个项目。name 必填且唯一；同一目录也不能重复注册。"""
    d = Path(path).expanduser().resolve()
    if not d.is_dir():
        raise ValueError(f"目录不存在：{d}")
    icon = assets.normalize_project_icon(icon)
    color = _clean_color(color)
    projects = load_projects()
    if find_project(projects, name) is not None:
        raise ValueError(f"项目名已存在：{name}")
    if any(p.path == d for p in projects):
        raise ValueError(f"该路径已注册：{d}")

    entry: dict = {"name": name, "path": str(d)}
    if group:
        entry["group"] = group
    if description:
        entry["description"] = description
    if icon:
        entry["icon"] = icon
    if color:
        entry["color"] = color
    if default_script:
        entry["default_script"] = default_script

    p = _entry_to_project(entry)
    projects.append(p)
    save_projects(projects)
    return p


def remove_project(name: str) -> Optional[Project]:
    """从注册表移除项目，返回被移除的项；不存在返回 None。

    注意：凭据管理器里的密码不会删除，可用 `csman secret delete` 清理。
    """
    projects = load_projects()
    p = find_project(projects, name)
    if p is None:
        return None
    projects.remove(p)
    save_projects(projects)
    return p


def attach_connection(project: str, name: str) -> Project:
    """让项目引用一个全局连接，同一项目内不能重复引用。"""
    projects = load_projects()
    p = _require_project(projects, project)
    c = connections.find_connection(name)
    if c is None:
        raise ValueError(f"未注册连接：{name}")
    if p.get_connection(c.name) is not None:
        raise ValueError(f"项目 {p.name} 已引用连接「{c.name}」")
    p.connections[c.name] = c
    save_projects(projects)
    return p


def detach_connection(project: str, name: str) -> Connection:
    """取消项目对某全局连接的引用，不影响全局连接本身。"""
    projects = load_projects()
    p = _require_project(projects, project)
    c = p.get_connection(name)
    if c is None:
        raise ValueError(f"项目 {p.name} 没有连接「{name}」")
    del p.connections[c.name]
    save_projects(projects)
    return c


# ---------- 全局连接的引用检查（直接读写 yaml，避免悬空引用被解析时丢掉） ----------


def _load_entries() -> list[dict]:
    if not PROJECTS_FILE.exists():
        return []
    data = yaml.safe_load(PROJECTS_FILE.read_text(encoding="utf-8")) or {}
    return [e for e in (data.get("projects") or []) if isinstance(e, dict)]


def _save_entries(entries: list[dict]) -> None:
    atomic_write_text(
        PROJECTS_FILE,
        yaml.safe_dump({"projects": entries}, allow_unicode=True, sort_keys=False),
    )


def _entry_name(entry: dict) -> str:
    return str(entry.get("name") or Path(str(entry.get("path", ""))).name)


def projects_referencing(name: str) -> list[str]:
    """返回引用了某个全局连接的项目名（大小写不敏感）。"""
    key = name.lower()
    return [
        _entry_name(e)
        for e in _load_entries()
        if any(str(r).lower() == key for r in (e.get("connections") or []))
    ]


def rename_connection_refs(old_name: str, new_name: str) -> list[str]:
    """把所有项目对 old_name 的引用改成 new_name，返回受影响项目名。"""
    key = old_name.lower()
    entries = _load_entries()
    changed: list[str] = []
    for entry in entries:
        refs = entry.get("connections") or []
        if not isinstance(refs, list):
            continue
        replaced = [new_name if str(r).lower() == key else r for r in refs]
        if replaced != refs:
            entry["connections"] = replaced
            changed.append(_entry_name(entry))
    if changed:
        _save_entries(entries)
    return changed


def detach_connection_from_all(name: str) -> list[str]:
    """从所有项目里摘除对某个全局连接的引用，返回受影响项目名。"""
    key = name.lower()
    entries = _load_entries()
    changed: list[str] = []
    for entry in entries:
        refs = entry.get("connections") or []
        if not isinstance(refs, list):
            continue
        kept = [r for r in refs if str(r).lower() != key]
        if len(kept) != len(refs):
            entry["connections"] = kept
            changed.append(_entry_name(entry))
    if changed:
        _save_entries(entries)
    return changed


def add_site(project: str, site: Site) -> Project:
    """给项目添加一个链接，链接名在项目内唯一。"""
    return _add_named(project, "sites", site)


def update_site(project: str, name: str, **fields) -> Site:
    """更新项目里一个链接的字段（只改传入的字段）。"""
    return _update_named(project, "sites", name, fields)


def remove_site(project: str, name: str) -> Site:
    """移出项目里的一个链接，返回被移除的链接。"""
    return _remove_named(project, "sites", name)


def add_tunnel(project: str, name: str, config: str) -> Project:
    """给项目登记一个 frpc 配置，隧道名在项目内唯一。"""
    return _add_named(project, "tunnels", Tunnel(name=name, config=config))


def update_tunnel(project: str, name: str, **fields) -> Tunnel:
    """更新隧道字段（只改传入的字段）。"""
    return _update_named(project, "tunnels", name, fields)


def remove_tunnel(project: str, name: str) -> Tunnel:
    """移出项目里的一个隧道，返回被移除的隧道。"""
    return _remove_named(project, "tunnels", name)


def add_secret(project: str, key: str, description: str = "") -> Project:
    """给项目声明一个密钥（值由 secrets 层存凭据管理器）。"""
    projects = load_projects()
    p = _require_project(projects, project)
    if key in p.secrets:
        raise ValueError(f"密钥已存在：{key}（现有：{', '.join(p.secrets) or '无'}）")
    p.secrets[key] = Secret(key=key, description=description)
    save_projects(projects)
    return p


def update_secret(project: str, key: str, description: str) -> Secret:
    """更新密钥备注。"""
    projects = load_projects()
    p = _require_project(projects, project)
    sec = p.secrets.get(key)
    if sec is None:
        raise ValueError(f"项目 {p.name} 没有密钥「{key}」")
    sec.description = description
    save_projects(projects)
    return sec


def remove_secret(project: str, key: str) -> Secret:
    """移除项目里的密钥声明（密码由 CLI 层同步删除）。"""
    projects = load_projects()
    p = _require_project(projects, project)
    sec = p.secrets.pop(key, None)
    if sec is None:
        raise ValueError(f"项目 {p.name} 没有密钥「{key}」")
    save_projects(projects)
    return sec


def add_database(project: str, db: Database) -> Project:
    """给项目添加一条数据库备忘，名字在项目内唯一。"""
    return _add_named(project, "databases", db)


def update_database(project: str, name: str, **fields) -> Database:
    """更新数据库备忘的字段（只改传入的字段）。"""
    return _update_named(project, "databases", name, fields)


def remove_database(project: str, name: str) -> Database:
    """移出数据库备忘，返回被移除的条目（密码由 CLI 层同步删除）。"""
    return _remove_named(project, "databases", name)


def add_open(project: str, target: OpenTarget) -> Project:
    """给项目添加一个打开方式，名字在项目内唯一。"""
    return _add_named(project, "opens", target)


def update_open(project: str, name: str, **fields) -> OpenTarget:
    """更新项目里一个打开方式的字段（只改传入的字段）。"""
    return _update_named(project, "opens", name, fields)


def remove_open(project: str, name: str) -> OpenTarget:
    """移出项目里的一个打开方式；是项目默认项时联动清空 default_open。"""
    projects = load_projects()
    p = _require_project(projects, project)
    t = p.opens.pop(name, None)
    if t is None:
        raise ValueError(f"项目 {p.name} 没有打开方式「{name}」")
    if p.default_open == name:
        p.default_open = ""
    save_projects(projects)
    return t


def set_default_open(project: str, name: str | None) -> Project:
    """设置项目的默认打开方式（name=None 清除）。"""
    projects = load_projects()
    p = _require_project(projects, project)
    if name is not None and name not in p.opens:
        raise ValueError(f"项目 {p.name} 没有打开方式「{name}」")
    p.default_open = name or ""
    save_projects(projects)
    return p


def rename_project(old_name: str, new_name: str) -> Project:
    """注册表内重命名项目，新名字必须唯一。

    注意：凭据管理器里的密码迁移由 CLI 层处理（secrets.migrate_service）。
    """
    projects = load_projects()
    p = _require_project(projects, old_name)
    if old_name == new_name:
        raise ValueError("新名字与当前名字相同")
    if find_project(projects, new_name) is not None:
        raise ValueError(f"项目名已存在：{new_name}")
    p.name = new_name
    save_projects(projects)
    return p


def update_project(
    name: str,
    new_name: Optional[str] = None,
    path: Optional[str] = None,
    group: Optional[str] = None,
    description: Optional[str] = None,
    default_script: Optional[str] = None,
    icon: Optional[str] = None,
    color: Optional[str] = None,
) -> Project:
    """修改项目信息。传 None 表示不改；传空字符串表示清除该字段。

    new_name 走重命名逻辑（必须唯一）；path 会校验目录存在且未被其他项目注册。
    """
    projects = load_projects()
    p = _require_project(projects, name)
    if new_name is not None and new_name != p.name:
        if not new_name.strip():
            raise ValueError("项目名不能为空")
        if find_project(projects, new_name) is not None:
            raise ValueError(f"项目名已存在：{new_name}")
        p.name = new_name
    if path is not None:
        d = Path(path).expanduser().resolve()
        if not d.is_dir():
            raise ValueError(f"目录不存在：{d}")
        if any(x is not p and x.path == d for x in projects):
            raise ValueError(f"该路径已注册：{d}")
        p.path = d
    if group is not None:
        p.group = group
    if description is not None:
        p.description = description
    if icon is not None:
        p.icon = assets.normalize_project_icon(icon)
    if color is not None:
        p.color = _clean_color(color)
    if default_script is not None:
        p.default_script = default_script or None
    save_projects(projects)
    return p
