"""资源行动作目录：设置页与详情页共用。

每个动作可以「直接显示在行尾」或「收进 … 菜单」，默认值对应现有布局。
配置存在 config.yaml 的 row_actions 里，键是「资源类型.动作」，值是是否行内显示。
"""

from __future__ import annotations

GROUPS: list[tuple[str, str]] = [
    ("connection", "SSH 连接"),
    ("database", "数据库"),
    ("tunnel", "隧道"),
    ("site", "链接"),
    ("secret", "密钥"),
    ("open", "打开方式"),
]

# id / label / icon 是设置页与菜单共用的；accent 表示「打开类」主操作，
# danger 表示危险操作；default 是默认是否直接显示在行内。
ROW_ACTIONS: dict[str, list[dict]] = {
    "connection": [
        dict(id="connect", label="连接（终端）", icon="terminal",
             accent=True, hint="连接 · 在新终端 SSH", default=True),
        dict(id="copy_password", label="复制密码", icon="key",
             hint="复制密码", default=True),
        dict(id="copy_command", label="复制 SSH 命令", icon="file-code",
             hint="复制 SSH 命令", default=False),
        dict(id="edit", label="修改 SSH 信息", icon="pencil",
             hint="修改 SSH 信息", default=False),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出连接", icon="x",
             hint="移出连接", danger=True, default=False),
    ],
    "database": [
        dict(id="copy_address", label="复制地址", icon="link",
             hint="复制数据库地址", default=True),
        dict(id="copy_password", label="复制密码", icon="key",
             hint="复制数据库密码", default=True),
        dict(id="edit", label="编辑数据库", icon="pencil",
             hint="编辑数据库", default=False),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出数据库", icon="x",
             hint="移出数据库", danger=True, default=False),
    ],
    "tunnel": [
        dict(id="play", label="启动隧道", icon="play",
             accent=True, hint="启动隧道", default=True),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出隧道", icon="x",
             hint="移出隧道", danger=True, default=False),
    ],
    "site": [
        dict(id="open", label="打开链接", icon="arrow-up-right",
             accent=True, hint="打开 · 在浏览器访问", default=True),
        dict(id="edit", label="修改链接", icon="pencil",
             hint="修改链接", default=False),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出链接", icon="x",
             hint="移出链接", danger=True, default=False),
    ],
    "secret": [
        dict(id="copy_password", label="复制密码", icon="key",
             hint="复制密码", default=True),
        dict(id="edit", label="修改密钥", icon="pencil",
             hint="修改密钥", default=False),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出密钥", icon="x",
             hint="移出密钥", danger=True, default=False),
    ],
    "open": [
        dict(id="open", label="打开", icon="folder-open",
             accent=True, hint="打开 · 用该方式打开项目", default=True),
        dict(id="edit", label="修改打开方式", icon="pencil",
             hint="修改打开方式", default=False),
        dict(id="export", label="导出 YAML", icon="file-text",
             hint="导出 YAML · 复制到剪贴板", default=False),
        dict(id="remove", label="移出打开方式", icon="x",
             hint="移出打开方式", danger=True, default=False),
    ],
}

ACTION_KEYS = {
    f"{kind}.{action['id']}"
    for kind, actions in ROW_ACTIONS.items()
    for action in actions
}


def ordered_actions(config: dict, kind: str) -> list[dict]:
    """返回该资源类型的动作，顺序取自配置；漏掉的（新增动作）按目录顺序补在末尾。"""
    actions = ROW_ACTIONS.get(kind, [])
    orders = config.get("row_action_order") if isinstance(config, dict) else None
    saved = orders.get(kind) if isinstance(orders, dict) else None
    if not isinstance(saved, list):
        return list(actions)
    by_id = {action["id"]: action for action in actions}
    result = [by_id[aid] for aid in saved if aid in by_id]
    result_ids = {action["id"] for action in result}
    result.extend(action for action in actions if action["id"] not in result_ids)
    return result


def move_action(config: dict, key: str, direction: str) -> tuple[str, list[str]]:
    """把某个动作上移 / 下移一格，返回（资源类型, 调整后的动作 id 顺序）。"""
    kind, action_id = key.split(".", 1)
    order = [action["id"] for action in ordered_actions(config, kind)]
    if action_id not in order:
        raise ValueError(f"未知动作：{key}")
    index = order.index(action_id)
    target = index - 1 if direction == "up" else index + 1
    if 0 <= target < len(order):
        order[index], order[target] = order[target], order[index]
    return kind, order


def inline_actions(config: dict, kind: str) -> set[str]:
    """返回该资源类型当前直接显示在行内的动作 id 集合。"""
    overrides = config.get("row_actions") if isinstance(config, dict) else None
    if not isinstance(overrides, dict):
        overrides = {}
    result = set()
    for action in ROW_ACTIONS.get(kind, []):
        value = overrides.get(f"{kind}.{action['id']}")
        if value is None:
            value = bool(action.get("default"))
        if value:
            result.add(action["id"])
    return result
