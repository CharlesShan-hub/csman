"""各业务弹窗（只声明字段，样板都在 FormDialog）。"""

from __future__ import annotations

import os

import customtkinter as ctk

from .. import backup as backup_mod
from .dialog_base import FormDialog, _ghost_button, _make_modal
from .icons import icon
from .theme import (
    ACCENT,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    DANGER,
    MUTED,
    SELECTED,
    TEXT,
    WARN,
)


# ---------- 各业务弹窗（只声明字段，样板都在 FormDialog） ----------


class ConnectionDialog(FormDialog):
    """添加 / 修改连接，提交后 on_submit(name, user, address, password, clear_password)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, user: str = "", address: str = ""):
        fields = [
            ("name", "连接名", name or "", "text"),
            ("user", "用户", user, "text"),
            ("address", "地址（host 或 host:port）", address, "text"),
            ("password", "密码（可空 = 不存密码）" if name is None else "密码（留空 = 不修改）", "", "password"),
        ]
        if name is not None:
            fields.append(("clear_password", "清除已保存的密码", False, "check"))
        super().__init__(
            master, title,
            lambda v: on_submit(
                v["name"], v["user"], v["address"], v["password"],
                bool(v.get("clear_password", False)),
            ),
            fields=fields,
            required=("name", "address"),
            size="420x450" if name is not None else "420x320",
            note=(
                "这是全局连接配置，修改会同步到所有引用它的项目。"
                if name is not None else ""
            ),
        )


class BackupExportDialog(FormDialog):
    """设置备份口令与口令提示，提交后 on_submit(password, hint)。"""

    def __init__(self, master, on_submit):
        def validate(values: dict) -> str | None:
            if len(values["password"]) < backup_mod.MIN_PASSWORD:
                return f"备份密码至少 {backup_mod.MIN_PASSWORD} 位"
            if values["password"] != values["confirm"]:
                return "两次输入的密码不一致"
            return None

        super().__init__(
            master, "导出加密备份",
            lambda v: on_submit(v["password"], v["hint"]),
            fields=[
                ("password", f"备份密码（至少 {backup_mod.MIN_PASSWORD} 位，忘了无法恢复）", "", "password"),
                ("confirm", "确认备份密码", "", "password"),
                ("hint", "口令提示（明文保存，别写真实密码）", "", "text"),
            ],
            required=("password", "confirm"),
            validate=validate,
            size="460x400",
        )


class BackupRestoreDialog(FormDialog):
    """输入备份口令，提交后 on_submit(password)。"""

    def __init__(self, master, on_submit):
        super().__init__(
            master, "恢复备份",
            lambda v: on_submit(v["password"]),
            fields=[("password", "备份密码", "", "password")],
            required=("password",),
            size="420x220",
        )


class HealthDialog(ctk.CTkToplevel):
    """体检结果：列出失效项，可定位到对应项目。"""

    def __init__(self, master, result: dict, on_locate=None):
        super().__init__(master)
        self.title("csman 体检")
        self.geometry("620x520")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.result = result
        self.on_locate = on_locate

        summary = (
            f"{result['errors']} 个错误 · {result['warnings']} 个提示 · "
            f"检查 {result['projects']} 个项目"
        )
        color = DANGER if result["errors"] else WARN if result["warnings"] else MUTED
        ctk.CTkLabel(
            self, text="体检结果", font=ctk.CTkFont(size=16, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=18, pady=(16, 0))
        ctk.CTkLabel(
            self, text=summary, text_color=color,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(fill="x", padx=18)

        body = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        body.pack(fill="both", expand=True, padx=14, pady=(8, 0))

        for item in result["items"]:
            row = ctk.CTkFrame(body, fg_color="transparent")
            row.pack(fill="x", pady=2)
            if item["project"] and on_locate is not None:
                _ghost_button(
                    row, "定位", lambda n=item["project"]: self._locate(n)
                ).pack(side="right")
            is_error = item["level"] == "error"
            ctk.CTkLabel(
                row, text="", width=18,
                image=icon(
                    "x" if is_error else "triangle-alert",
                    DANGER if is_error else WARN, 13,
                ),
            ).pack(side="left", anchor="n")
            text = (
                f"{item['project']} · {item['message']}"
                if item["project"] else item["message"]
            )
            ctk.CTkLabel(
                row, text=text, text_color=TEXT, anchor="w", justify="left",
                wraplength=490, font=ctk.CTkFont(size=12),
            ).pack(side="left", fill="x", expand=True)

        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.pack(fill="x", padx=18, pady=12)
        ctk.CTkButton(
            footer, text="复制清单", width=90, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=MUTED, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self._copy,
        ).pack(side="left")
        ctk.CTkButton(
            footer, text="关闭", width=90, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.destroy,
        ).pack(side="right")

        _make_modal(self)

    def _copy(self) -> None:
        lines = []
        for item in self.result["items"]:
            tag = "错误" if item["level"] == "error" else "提示"
            who = f"{item['project']} · " if item["project"] else ""
            lines.append(f"[{tag}] {who}{item['message']}")
        self.clipboard_clear()
        self.clipboard_append("\n".join(lines))
        self.update()

    def _locate(self, name: str) -> None:
        if self.on_locate is not None:
            self.on_locate(name)
        self.destroy()


class ConnectionPickerDialog(ctk.CTkToplevel):
    """从全局连接里挑一个添加到项目，支持按名字 / 地址 / 用户搜索。"""

    def __init__(self, master, connections_list: list[dict], on_pick, on_create=None):
        super().__init__(master)
        self.title("添加连接")
        self.geometry("520x470")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.on_pick = on_pick
        self.on_create = on_create
        self.all = sorted(
            connections_list,
            key=lambda c: (c["name"].casefold(), c["host"].casefold()),
        )
        ctk.CTkLabel(
            self, text="选择一个已保存的全局连接", anchor="w",
            font=ctk.CTkFont(size=14, weight="bold"), text_color=TEXT,
        ).pack(fill="x", padx=18, pady=(14, 0))

        self._query = ctk.StringVar()
        ctk.CTkEntry(
            self, textvariable=self._query, height=32, corner_radius=8,
            placeholder_text="搜索连接名 / 地址 / 用户",
            fg_color=CARD, border_color=BORDER, text_color=TEXT,
            placeholder_text_color=MUTED,
        ).pack(fill="x", padx=18, pady=(8, 0))
        self._query.trace_add("write", lambda *_: self._render())

        self.frame = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.frame.pack(fill="both", expand=True, padx=18, pady=(6, 0))
        self._render()

        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.pack(fill="x", padx=18, pady=12)
        if on_create is not None:
            ctk.CTkButton(
                footer, text="＋ 新建连接", width=110, height=30, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=ACCENT, hover_color=SELECTED,
                font=ctk.CTkFont(size=12), command=self._create,
            ).pack(side="left")
        ctk.CTkButton(
            footer, text="取消", width=100, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.destroy,
        ).pack(side="right")
        _make_modal(self)

    def _render(self) -> None:
        for w in self.frame.winfo_children():
            w.destroy()
        q = self._query.get().strip().lower()
        items = [
            c for c in self.all
            if not q
            or q in c["name"].lower()
            or q in c["host"].lower()
            or q in c["user"].lower()
        ]
        if not items:
            text = (
                "还没有全局连接，点左下角「新建连接」"
                if not self.all
                else "没有匹配的连接"
            )
            ctk.CTkLabel(
                self.frame, text=text, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x")
            return
        for c in items:
            info = f"{c['user']}@" if c["user"] else ""
            info += c["host"] + (f":{c['port']}" if c["port"] else "")
            ctk.CTkButton(
                self.frame, text=f"{c['name']}  {info}", anchor="w", height=32,
                corner_radius=8, fg_color="transparent", text_color=TEXT,
                hover_color=CARD_HOVER, font=ctk.CTkFont(size=12),
                command=lambda cc=c: self._pick(cc),
            ).pack(fill="x", pady=2)

    def _pick(self, c: dict) -> None:
        self.on_pick(c["name"])
        self.destroy()

    def _create(self) -> None:
        # 先关掉选择框，让新建连接的弹窗独占焦点
        self.destroy()
        self.on_create()
        self.destroy()


class SiteDialog(FormDialog):
    """添加 / 修改链接，提交后 on_submit(name, url, desc)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, url: str = "", desc: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["url"], v["desc"]),
            fields=[
                ("name", "链接名", name or "", "text"),
                ("url", "网址（内网 / Git 仓库 / 文档 / Jira 等）", url, "text"),
                ("desc", "备注（可空）", desc, "text"),
            ],
            required=("name", "url"),
            readonly=() if name is None else ("name",),
            size="460x280",
        )


class TunnelDialog(FormDialog):
    """添加 / 修改隧道，提交后 on_submit(name, config)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, config: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["config"]),
            fields=[
                ("name", "隧道名", name or "", "text"),
                ("config", "frpc 配置文件（相对项目或绝对路径）", config, "text"),
            ],
            required=("name", "config"),
            size="480x240",
        )


class SecretDialog(FormDialog):
    """添加 / 修改密钥，提交后 on_submit(key, desc, value, clear)。"""

    def __init__(self, master, title: str, on_submit, key: str | None = None, desc: str = ""):
        editing = key is not None
        fields = [
            ("key", "键名（项目内唯一）", key or "", "text"),
            ("desc", "备注（可空）", desc, "text"),
            ("value", "密码（可空 = 先不存）" if not editing else "密码（留空 = 不修改）", "", "password"),
        ]
        if editing:
            fields.append(("clear", "清除已保存的密码", False, "check"))
        super().__init__(
            master, title,
            lambda v: on_submit(
                v["key"], v["desc"], v["value"], bool(v.get("clear", False)),
            ),
            fields=fields,
            required=("key",),
            readonly=() if not editing else ("key",),
            size="420x340" if not editing else "420x380",
        )


class DatabaseDialog(FormDialog):
    """添加 / 修改数据库备忘。

    提交后 on_submit(name, kind, host, port, database, username, note, password, clear)。
    port 是字符串（空 = 无端口）；密码留空在编辑时表示不修改。
    """

    KINDS = ["MySQL", "PostgreSQL", "Redis", "SQL Server", "Oracle", "MongoDB", "SQLite"]

    def __init__(
        self,
        master,
        title: str,
        on_submit,
        name: str | None = None,
        kind: str = "",
        host: str = "",
        port: str = "",
        database: str = "",
        username: str = "",
        note: str = "",
    ):
        editing = name is not None
        fields = [
            ("name", "备忘名（项目内唯一）", name or "", "text"),
            ("kind", "类型", kind, "combo_edit"),
            ("host", "地址（可空）", host, "text"),
            ("port", "端口（可空）", port, "text"),
            ("database", "库名（可空）", database, "text"),
            ("username", "用户名（可空）", username, "text"),
            ("note", "备注（可空）", note, "text"),
            ("password", "密码（可空 = 不存密码）" if not editing else "密码（留空 = 不修改）", "", "password"),
        ]
        if editing:
            fields.append(("clear_password", "清除已保存的密码", False, "check"))
        super().__init__(
            master, title,
            lambda v: on_submit(
                v["name"], v["kind"], v["host"], v["port"], v["database"],
                v["username"], v["note"], v["password"],
                bool(v.get("clear_password", False)),
            ),
            fields=fields,
            required=("name",),
            readonly=() if not editing else ("name",),
            validate=lambda v: "端口必须是数字" if v["port"] and not v["port"].isdigit() else None,
            combo_options={"kind": self.KINDS},
            size="480x560" if editing else "480x520",
        )


class OpenDialog(FormDialog):
    """添加 / 修改打开方式，提交后 on_submit(name, editor, directory)。

    editor_names 是编辑器注册表里的名字列表；下拉里选「（全局默认）」
    表示编辑器留空，csman open 时用全局默认编辑器。
    """

    GLOBAL_EDITOR = "（全局默认）"

    def __init__(
        self,
        master,
        title: str,
        on_submit,
        name: str | None = None,
        editor: str = "",
        directory: str = "",
        editor_names: list[str] | None = None,
    ):
        names = list(editor_names or [])
        initial = editor if editor in names else self.GLOBAL_EDITOR
        super().__init__(
            master, title,
            lambda v: on_submit(
                v["name"],
                "" if v["editor"] == self.GLOBAL_EDITOR else v["editor"],
                v["dir"],
            ),
            fields=[
                ("name", "打开方式名", name or "", "text"),
                ("editor", "编辑器", initial, "combo"),
                ("dir", "目录（空 = 项目根；可相对项目路径）", directory, "dir"),
            ],
            required=("name",),
            readonly=() if name is None else ("name",),
            validate=lambda v: None
            if v["editor"] == self.GLOBAL_EDITOR or v["dir"]
            else "编辑器选了全局默认时，目录不能为空（否则打开方式和项目根重复）",
            combo_options={"editor": [self.GLOBAL_EDITOR, *names]},
            size="460x340",
        )


class ProjectDialog(FormDialog):
    """添加 / 修改项目，提交后 on_submit(name, path, group, desc, icon, color)。"""

    def __init__(self, master, title: str, on_submit, name: str = "", path: str = "", group: str = "", desc: str = "", icon: str = "", color: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(
                v["name"], v["path"], v["group"], v["desc"], v["icon"], v["color"]
            ),
            fields=[
                ("name", "项目名（唯一）", name, "text"),
                ("path", "项目目录", path, "dir"),
                ("group", "分组（可空，如 工作 / 个人）", group, "text"),
                ("color", "头像颜色（默认按项目名自动）", color, "color"),
                ("icon", "项目图标（默认彩色首字母）", icon, "icon"),
                ("desc", "备注（可空，可多行：注意事项 / 部署说明）", desc, "multiline"),
            ],
            required=("name", "path"),
            validate=lambda v: None if os.path.isdir(v["path"]) else f"目录不存在：{v['path']}",
            size="520x600",
        )


class ScriptNoteDialog(FormDialog):
    """编辑脚本备注，提交后 on_submit(note)。"""

    def __init__(self, master, title: str, on_submit, note: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["note"]),
            fields=[
                ("note", "备注（可空、可多行；悬浮脚本时显示在底部状态栏）", note, "multiline"),
            ],
            size="520x360",
        )


class EditorDialog(FormDialog):
    """添加 / 修改编辑器，提交后 on_submit(name, path)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, path: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["path"]),
            fields=[
                ("name", "编辑器名", name or "", "text"),
                ("path", "路径（可执行文件 / 快捷方式 / 文件夹）", path, "file"),
            ],
            required=("name", "path"),
            readonly=() if name is None else ("name",),
            size="520x250",
        )
