"""csman GUI 的全部弹窗。

FormDialog 是通用表单基类：子类只需声明字段列表和提交回调，
输入框生成、必填校验、目录/文件浏览、置顶等样板都在基类处理。
"""

from __future__ import annotations

import os
import webbrowser
from pathlib import Path
from tkinter import filedialog

import customtkinter as ctk
from PIL import Image

from .. import __version__, backup as backup_mod
from .. import winenv
from ..assets import DEFAULT_LOGO, list_logos, logo_dir
from ..backend import csman_exe, load_connections_json, load_editors_json
from .message import ask_yes_no, show_error, show_info, show_warning
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    DANGER,
    ICON_URL,
    MUTED,
    SELECTED,
    SIDEBAR,
    TEXT,
    WARN,
)


def _make_modal(dialog: ctk.CTkToplevel) -> None:
    """让弹窗置顶、抢焦点并独占输入。

    Windows 下 Toplevel 默认会被主窗口盖住，必须显式 transient + topmost + lift。
    """
    # 弹窗也用当前图标：顺带让 CTkToplevel 跳过 200ms 后自带的蓝色图标覆盖
    ico = getattr(dialog.master, "_logo_ico", None)
    if ico:
        try:
            dialog.iconbitmap(ico)
        except Exception:
            pass
    dialog.transient(dialog.master)
    dialog.attributes("-topmost", True)

    def _pin() -> None:
        dialog.attributes("-topmost", True)
        dialog.lift()
        dialog.focus_force()
        dialog.grab_set()

    dialog.after(200, _pin)


def _ghost_button(parent, text: str, command) -> ctk.CTkButton:
    """行内幽灵按钮（✎ 编辑 / ✕ 移出这类弱操作），样式统一。"""
    return ctk.CTkButton(
        parent, text=text, width=32, height=26, corner_radius=8,
        fg_color="transparent", text_color=MUTED, hover_color=CARD_HOVER,
        font=ctk.CTkFont(size=12), command=command,
    )


# ---------- 通用表单弹窗 ----------


class FormDialog(ctk.CTkToplevel):
    """表单弹窗基类。

    fields: [(键名, 标签, 初始值, 控件类型)]，控件类型：
        text     单行输入
        password 密码输入（显示 ●）
        dir      目录输入 + 浏览按钮
        file     文件输入 + 浏览按钮（选 exe / lnk）
        combo    下拉选择（选项在 combo_options[键名] 里，只能选不能输）
        combo_edit 可输入的下拉（预设选项在 combo_options 里，也能自己填）
        multiline 多行文本
        check    勾选框（值为 bool）
    required 里的键不能为空；readonly 里的键置灰（编辑时名字不可改）。
    validate(values) 返回错误文案（None 表示通过），用于必填之外的校验。
    提交时调用 on_submit(values: dict[str, object])。
    """

    def __init__(
        self,
        master,
        title: str,
        on_submit,
        fields: list[tuple[str, str, object, str]],
        required: tuple[str, ...] = (),
        readonly: tuple[str, ...] = (),
        validate=None,
        combo_options: dict[str, list[str]] | None = None,
        size: str = "460x320",
    ):
        super().__init__(master)
        self.title(title)
        self.geometry(size)
        self.resizable(False, False)
        self.configure(fg_color=BG)
        self.on_submit = on_submit
        self.required = required
        self.validate = validate
        self.labels = {key: label for key, label, _, _ in fields}
        self.entries: dict = {}

        combo_options = combo_options or {}
        first = None
        for i, (key, label, value, kind) in enumerate(fields):
            if kind == "check":
                entry = ctk.CTkCheckBox(
                    self, text=label, text_color=TEXT, font=ctk.CTkFont(size=12),
                    border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
                )
                entry.pack(fill="x", padx=18, pady=(14 if i == 0 else 10, 0))
                if value:
                    entry.select()
                self.entries[key] = entry
                if first is None and key not in readonly:
                    first = entry
                continue
            ctk.CTkLabel(
                self, text=label, anchor="w", text_color=MUTED,
                font=ctk.CTkFont(size=12),
            ).pack(fill="x", padx=18, pady=(14 if i == 0 else 10, 0))
            if kind in ("combo", "combo_edit"):
                entry = ctk.CTkComboBox(
                    self, values=combo_options.get(key, []),
                    state="readonly" if kind == "combo" else "normal",
                    fg_color=CARD, border_color=BORDER, text_color=TEXT,
                    button_color=CARD_HOVER, button_hover_color=BORDER,
                    dropdown_fg_color=CARD, dropdown_hover_color=CARD_HOVER,
                    dropdown_text_color=TEXT,
                )
                entry.pack(fill="x", padx=18)
                entry.set(value)
            elif kind == "multiline":
                entry = ctk.CTkTextbox(
                    self, height=90, fg_color=CARD, border_width=1,
                    border_color=BORDER, text_color=TEXT, wrap="word",
                )
                entry.pack(fill="x", padx=18)
                if value:
                    entry.insert("1.0", value)
            else:
                entry = ctk.CTkEntry(
                    self, show="●" if kind == "password" else "",
                    fg_color=CARD, border_color=BORDER, text_color=TEXT,
                    placeholder_text_color=MUTED,
                )
                entry.pack(fill="x", padx=18)
                if value:
                    entry.insert(0, value)
            if key in readonly:
                entry.configure(state="disabled")
            self.entries[key] = entry
            if kind in ("dir", "file"):
                ctk.CTkButton(
                    self,
                    text="📁 浏览目录..." if kind == "dir" else "📁 浏览...",
                    height=28, corner_radius=8, fg_color="transparent",
                    border_width=1, border_color=BORDER, text_color=MUTED,
                    hover_color=CARD_HOVER,
                    command=lambda e=entry, k=kind: self._browse(e, k),
                ).pack(fill="x", padx=18, pady=(6, 0))
            if first is None and key not in readonly:
                first = entry

        ctk.CTkButton(
            self, text="保存", width=100, height=32, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"), command=self._submit,
        ).pack(pady=16)
        (first or self).focus_set()
        _make_modal(self)

    def _browse(self, entry: ctk.CTkEntry, kind: str) -> None:
        if kind == "dir":
            picked = filedialog.askdirectory(parent=self, title="选择目录")
        else:
            picked = filedialog.askopenfilename(
                parent=self, title="选择程序",
                filetypes=[("程序", "*.exe"), ("快捷方式", "*.lnk"), ("全部文件", "*.*")],
            )
        if picked:
            entry.delete(0, "end")
            entry.insert(0, os.path.normpath(picked))

    def _warn(self, msg: str) -> None:
        show_warning(self, msg)

    def _submit(self) -> None:
        def value_of(e):
            if isinstance(e, ctk.CTkCheckBox):
                return bool(e.get())
            if isinstance(e, ctk.CTkTextbox):
                return e.get("1.0", "end-1c").strip()
            return e.get().strip()

        values = {key: value_of(e) for key, e in self.entries.items()}
        missing = [self.labels[k].split("（")[0] for k in self.required if not values[k]]
        if missing:
            self._warn(f"{'、'.join(missing)}不能为空")
            return
        error = self.validate(values) if self.validate else None
        if error:
            self._warn(error)
            return
        self.on_submit(values)
        self.destroy()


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
            size="420x420" if name is not None else "420x320",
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
                row, text="✕" if is_error else "!", width=18,
                text_color=DANGER if is_error else WARN,
                font=ctk.CTkFont(size=12, weight="bold"),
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

    def __init__(self, master, connections_list: list[dict], on_pick):
        super().__init__(master)
        self.title("添加连接")
        self.geometry("520x470")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.on_pick = on_pick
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

        ctk.CTkButton(
            self, text="取消", width=100, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.destroy,
        ).pack(pady=12)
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
            ctk.CTkLabel(
                self.frame, text="没有匹配的连接", text_color=MUTED,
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
    """添加 / 修改项目，提交后 on_submit(name, path, group, desc)。"""

    def __init__(self, master, title: str, on_submit, name: str = "", path: str = "", group: str = "", desc: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["path"], v["group"], v["desc"]),
            fields=[
                ("name", "项目名（唯一）", name, "text"),
                ("path", "项目目录", path, "dir"),
                ("group", "分组（可空，如 工作 / 个人）", group, "text"),
                ("desc", "备注（可空，可多行：注意事项 / 部署说明）", desc, "multiline"),
            ],
            required=("name", "path"),
            validate=lambda v: None if os.path.isdir(v["path"]) else f"目录不存在：{v['path']}",
            size="520x500",
        )


class EditorDialog(FormDialog):
    """添加 / 修改编辑器，提交后 on_submit(name, path)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, path: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["path"]),
            fields=[
                ("name", "编辑器名", name or "", "text"),
                ("path", "路径（exe / lnk / 含快捷方式的文件夹）", path, "file"),
            ],
            required=("name", "path"),
            readonly=() if name is None else ("name",),
            size="520x250",
        )


# ---------- 设置弹窗 ----------


class SettingsDialog(ctk.CTkToplevel):
    """全局设置弹窗：左侧分类导航 + 右侧内容（连接 / 编辑器 / 图标 / 命令行 / 备份）。"""

    def __init__(
        self,
        master,
        connections_list: list[dict] | None = None,
        editors_list: list[dict] | None = None,
        run_action=None,
        config: dict | None = None,
        logo: str | None = None,
        on_logo_change=None,
    ):
        super().__init__(master)
        self.title("csman 设置")
        self.geometry("780x600")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.run_action = run_action
        self.connections = list(connections_list or [])
        self.editors = list(editors_list or [])
        self.config = dict(config or {})
        self.logo = logo or DEFAULT_LOGO
        self.on_logo_change = on_logo_change
        try:
            self._exe = csman_exe()
            self._exe_dir = str(Path(self._exe).parent)
        except Exception:
            self._exe, self._exe_dir = "", ""

        self.grid_rowconfigure(0, weight=1)
        self.grid_columnconfigure(0, weight=1)

        # ---- 左边导航 / 右边内容 ----
        body = ctk.CTkFrame(self, fg_color="transparent")
        body.grid(row=0, column=0, sticky="nsew", padx=14, pady=(14, 0))

        nav = ctk.CTkFrame(body, fg_color=SIDEBAR, corner_radius=12, width=150)
        nav.pack(side="left", fill="y")
        nav.pack_propagate(False)
        ctk.CTkLabel(
            nav, text="设置", text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=13, weight="bold"),
        ).pack(fill="x", padx=14, pady=(14, 8))
        ctk.CTkLabel(
            nav, text=f"v{__version__}", text_color=MUTED, anchor="w",
            font=ctk.CTkFont(size=11),
        ).pack(side="bottom", fill="x", padx=14, pady=12)

        self.content = ctk.CTkFrame(body, fg_color="transparent")
        self.content.pack(side="left", fill="both", expand=True, padx=(12, 0))
        self.content.grid_rowconfigure(0, weight=1)
        self.content.grid_columnconfigure(0, weight=1)

        self.pages: dict[str, ctk.CTkFrame] = {}
        self._nav_buttons: dict[str, ctk.CTkButton] = {}
        for name in ("连接", "编辑器", "图标", "命令行", "备份与恢复"):
            frame = ctk.CTkFrame(self.content, fg_color="transparent")
            frame.grid(row=0, column=0, sticky="nsew")
            self.pages[name] = frame
            btn = ctk.CTkButton(
                nav, text=name, anchor="w", height=34, corner_radius=8,
                fg_color="transparent", text_color=MUTED, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=13),
                command=lambda n=name: self._show_page(n),
            )
            btn.pack(fill="x", padx=8, pady=2)
            self._nav_buttons[name] = btn

        self._build_connections_page(self.pages["连接"])
        self._build_editors_page(self.pages["编辑器"])
        self._build_logo_page(self.pages["图标"])
        self._build_command_page(self.pages["命令行"])
        self._build_backup_page(self.pages["备份与恢复"])
        self._show_page("连接")

        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.grid(row=1, column=0, sticky="ew", padx=18, pady=10)
        ctk.CTkButton(
            footer, text="关闭", width=100, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.destroy,
        ).pack(side="right")
        _make_modal(self)

    def _show_page(self, name: str) -> None:
        for key, btn in self._nav_buttons.items():
            active = key == name
            btn.configure(
                fg_color=SELECTED if active else "transparent",
                text_color=TEXT if active else MUTED,
            )
        self.pages[name].tkraise()

    # ---------- 各设置页 ----------

    def _build_connections_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="连接（全局）", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        ctk.CTkButton(
            head, width=26, height=24, text="＋", fg_color="transparent",
            border_width=1, border_color=BORDER, text_color=MUTED,
            hover_color=CARD_HOVER, command=self.add_connection,
        ).pack(side="right")
        ctk.CTkLabel(
            page, text="项目只保存连接名；修改会同步到所有引用项目",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        self._conn_query = ctk.StringVar()
        ctk.CTkEntry(
            page, textvariable=self._conn_query, height=32, corner_radius=8,
            placeholder_text="搜索连接名 / 地址 / 用户",
            fg_color=CARD, border_color=BORDER, text_color=TEXT,
            placeholder_text_color=MUTED,
        ).pack(fill="x", padx=4, pady=(8, 0))
        self._conn_query.trace_add("write", lambda *_: self._render_connections())

        self.connection_list_frame = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.connection_list_frame.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_connections()

    def _build_editors_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="编辑器（勾选＝全局默认）",
            font=ctk.CTkFont(size=15, weight="bold"), text_color=TEXT, anchor="w",
        ).pack(side="left")
        ctk.CTkButton(
            head, width=26, height=24, text="＋", fg_color="transparent",
            border_width=1, border_color=BORDER, text_color=MUTED,
            hover_color=CARD_HOVER, command=self.add_editor,
        ).pack(side="right")
        ctk.CTkLabel(
            page, text="勾哪一个，csman open / 「编辑器打开」就用哪一个（立即生效）",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        # 所有勾选框共享一个变量，天然互斥：勾谁谁默认
        self._editor_default_var = ctk.StringVar(
            value=next((e["name"] for e in self.editors if e.get("is_default")), "")
        )

        self.editor_list_frame = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.editor_list_frame.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_editors()

    def _build_logo_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="应用图标", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="点一个就立即换上（保存在 ~/.csman/config.yaml）",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkButton(
            page, text="图标素材来自 iconfont「猫猫合集」↗", height=22,
            fg_color="transparent", hover_color=CARD_HOVER, text_color=MUTED,
            anchor="w", font=ctk.CTkFont(size=11),
            command=lambda: webbrowser.open(ICON_URL),
        ).pack(fill="x", padx=4, pady=(0, 6))

        grid = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        grid.pack(fill="both", expand=True, padx=4)
        names = list_logos()
        if not names:
            ctk.CTkLabel(
                grid, text="没有找到图标资源（assets/logos/png）",
                text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x")
            return

        self._logo_images: list[ctk.CTkImage] = []
        self._logo_buttons: dict[str, ctk.CTkButton] = {}
        columns = 4
        for i, name in enumerate(names):
            try:
                with Image.open(logo_dir() / f"{name}.png") as im:
                    image = ctk.CTkImage(light_image=im.convert("RGBA"), size=(64, 64))
            except Exception:
                continue
            self._logo_images.append(image)  # 持有引用，防止被回收
            btn = ctk.CTkButton(
                grid, text=name, image=image, compound="top",
                width=112, height=112, corner_radius=10,
                fg_color=CARD, hover_color=CARD_HOVER, text_color=TEXT,
                border_width=2, border_color=ACCENT if name == self.logo else BORDER,
                font=ctk.CTkFont(size=12),
                command=lambda n=name: self._pick_logo(n),
            )
            btn.grid(row=i // columns, column=i % columns, padx=6, pady=6, sticky="nsew")
            self._logo_buttons[name] = btn
        for c in range(columns):
            grid.grid_columnconfigure(c, weight=1)

    def _pick_logo(self, name: str) -> None:
        if name == self.logo or self.run_action is None:
            return

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                return
            self.logo = name
            self._mark_logo()
            if self.on_logo_change is not None:
                self.on_logo_change(name)

        self.run_action(
            "config", "logo", name, ok_msg=f"已应用图标：{name}", on_done=done,
        )

    def _mark_logo(self) -> None:
        for name, btn in self._logo_buttons.items():
            btn.configure(border_color=ACCENT if name == self.logo else BORDER)

    def _build_command_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="命令行", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        self._terminal_map = {
            "Windows Terminal": "wt",
            "PowerShell": "powershell",
            "cmd": "cmd",
        }
        current = str(self.config.get("terminal", "wt"))
        current_label = next(
            (k for k, v in self._terminal_map.items() if v == current),
            "Windows Terminal",
        )
        terminal_menu = ctk.CTkOptionMenu(
            head, values=list(self._terminal_map), width=150, height=26,
            corner_radius=8, fg_color=CARD, button_color=CARD_HOVER,
            button_hover_color=BORDER, text_color=TEXT,
            dropdown_fg_color=CARD, dropdown_hover_color=CARD_HOVER,
            dropdown_text_color=TEXT, font=ctk.CTkFont(size=12),
            command=self._change_terminal,
        )
        terminal_menu.set(current_label)
        terminal_menu.pack(side="right")
        ctk.CTkLabel(
            head, text="新终端", text_color=MUTED, font=ctk.CTkFont(size=11),
        ).pack(side="right", padx=(0, 6))
        ctk.CTkLabel(
            page, text="运行脚本 / SSH 时用哪种终端窗口打开",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        ctk.CTkFrame(page, height=1, fg_color=BORDER).pack(
            fill="x", padx=4, pady=(14, 0)
        )
        ctk.CTkLabel(
            page, text="直接使用 csman 命令", text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=13, weight="bold"),
        ).pack(fill="x", padx=4, pady=(14, 0))
        ctk.CTkLabel(
            page, text="把 exe 所在目录加入用户 PATH，之后任意终端都能敲 csman",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)
        self._path_label = ctk.CTkLabel(
            page, text="", text_color=MUTED, font=ctk.CTkFont(size=11),
            anchor="w", justify="left", wraplength=520,
        )
        self._path_label.pack(fill="x", padx=4, pady=(6, 0))
        path_row = ctk.CTkFrame(page, fg_color="transparent")
        path_row.pack(fill="x", padx=4, pady=(2, 0))
        self._path_status = ctk.CTkLabel(
            path_row, text="", text_color=MUTED,
            font=ctk.CTkFont(size=11), anchor="w",
        )
        self._path_status.pack(side="left", fill="x", expand=True)
        self._path_button = ctk.CTkButton(
            path_row, text="加入 PATH", width=100, height=26, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self._toggle_path,
        )
        self._path_button.pack(side="right")
        self._render_path_state()

    def _build_backup_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="备份与恢复", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="导出 .csmanbak：AES-256 加密，含密码；口令忘了无法恢复",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4, pady=(0, 8))
        row = ctk.CTkFrame(page, fg_color="transparent")
        row.pack(fill="x", padx=4)
        ctk.CTkButton(
            row, text="导出加密备份", height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.export_backup,
        ).pack(side="left")
        ctk.CTkButton(
            row, text="从备份恢复", height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=MUTED, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self.import_backup,
        ).pack(side="left", padx=(8, 0))
        ctk.CTkLabel(
            page, text="恢复会先把当前配置留底到 ~/.csman/restore-bak-时间戳/",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4, pady=(10, 0))

    # ---------- 全局连接 ----------

    def _render_connections(self) -> None:
        for w in self.connection_list_frame.winfo_children():
            w.destroy()
        q = self._conn_query.get().strip().lower()
        items = sorted(
            self.connections,
            key=lambda c: (c["name"].casefold(), c["host"].casefold()),
        )
        if q:
            items = [
                c for c in items
                if q in c["name"].lower()
                or q in c["host"].lower()
                or q in c["user"].lower()
            ]
        if not items:
            text = "没有匹配的连接" if q else "还没有全局连接，点右上角 ＋ 添加"
            ctk.CTkLabel(
                self.connection_list_frame, text=text, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x")
            return
        for c in items:
            row = ctk.CTkFrame(self.connection_list_frame, fg_color="transparent")
            row.pack(fill="x", pady=2)
            _ghost_button(row, "✕", lambda cc=c: self.remove_connection(cc)).pack(side="right")
            _ghost_button(row, "✎", lambda cc=c: self.edit_connection(cc)).pack(side="right")
            info = f"{c['user']}@" if c["user"] else ""
            info += c["host"] + (f":{c['port']}" if c["port"] else "")
            ctk.CTkLabel(
                row, text=c["name"], text_color=TEXT,
                font=ctk.CTkFont(size=13), anchor="w",
            ).pack(side="left")
            ctk.CTkLabel(
                row, text=info, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(side="left", padx=(8, 0), fill="x", expand=True)
            if c.get("has_password"):
                ctk.CTkLabel(
                    row, text="密码 ✓", text_color=ACCENT,
                    font=ctk.CTkFont(size=11, weight="bold"),
                ).pack(side="left", padx=(6, 6))

    def _refresh_connections(self) -> None:
        try:
            self.connections = load_connections_json()
        except Exception as err:
            show_error(self, f"刷新连接列表失败：{err}")
            return
        self._render_connections()

    def _after_connection_change(self, ok: bool, msg: str) -> None:
        if not ok:
            return
        self._refresh_connections()
        if hasattr(self.master, "reload_projects"):
            self.master.reload_projects()

    def add_connection(self) -> None:
        def submit(
            name: str, user: str, address: str, password: str, _clear: bool
        ) -> None:
            # --password 必须显式传（空串=不存密码），否则子进程会卡在隐藏输入上
            self.run_action(
                "connection-add", name, user, address, "--password", password,
                ok_msg=f"已添加连接：{name}", on_done=self._after_connection_change,
            )

        ConnectionDialog(self, "添加全局连接", submit)

    def edit_connection(self, c: dict) -> None:
        address = c["host"] + (f":{c['port']}" if c["port"] else "")

        def submit(
            name: str, user: str, addr: str, password: str, clear: bool
        ) -> None:
            args = ["connection-edit", c["name"], "--name", name, "--user", user, "--host", addr]
            if clear:
                args += ["--password", ""]  # 显式清空
            elif password:  # 留空 = 不修改密码
                args += ["--password", password]
            self.run_action(
                *args, ok_msg=f"已更新连接：{name}", on_done=self._after_connection_change,
            )

        ConnectionDialog(
            self, f"修改全局连接 · {c['name']}", submit,
            name=c["name"], user=c["user"], address=address,
        )

    def remove_connection(self, c: dict) -> None:
        if not ask_yes_no(
            self,
            f"确定移出全局连接「{c['name']}」？\n密码也会删除；仍被项目引用时会失败。",
            danger=True,
        ):
            return
        self.run_action(
            "connection-remove", c["name"], "-y", ok_msg=f"已移出连接：{c['name']}",
            on_done=self._after_connection_change,
        )

    # ---------- 编辑器 ----------

    def _render_editors(self) -> None:
        for w in self.editor_list_frame.winfo_children():
            w.destroy()
        if not self.editors:
            ctk.CTkLabel(
                self.editor_list_frame, text="还没有注册编辑器，点右上角 ＋ 添加",
                text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x")
            return
        for e in self.editors:
            row = ctk.CTkFrame(self.editor_list_frame, fg_color="transparent")
            row.pack(fill="x", pady=2)
            # 勾选 = 全局默认编辑器（互斥，勾完立即保存）
            ctk.CTkCheckBox(
                row, width=22, text="", variable=self._editor_default_var,
                onvalue=e["name"], offvalue="",
                checkbox_width=18, checkbox_height=18,
                border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
                command=self._on_editor_default_toggle,
            ).pack(side="left", padx=(0, 8))
            # side="right" 从右往左排：✕ ✎
            _ghost_button(row, "✕", lambda ee=e: self.remove_editor(ee)).pack(side="right")
            _ghost_button(row, "✎", lambda ee=e: self.edit_editor(ee)).pack(side="right")
            label = f"{e['name']}  {e['path']}"
            if e.get("args"):
                label += f"  ({e['args']})"
            ctk.CTkLabel(
                row, text=label, text_color=TEXT,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(side="left", fill="x", expand=True)

    def _refresh_editors(self) -> None:
        try:
            self.editors = load_editors_json()
        except Exception as err:
            show_error(self, f"刷新编辑器列表失败：{err}")
            return
        # 勾选状态跟随默认标记（比如默认编辑器被移出后勾选框清空）
        self._editor_default_var.set(
            next((e["name"] for e in self.editors if e.get("is_default")), "")
        )
        self._render_editors()

    def _on_editor_default_toggle(self) -> None:
        name = self._editor_default_var.get()
        if not name:
            # 全局默认必须有一个：取消勾选无效，勾选框弹回当前默认
            cur = next((e["name"] for e in self.editors if e.get("is_default")), "")
            if cur:
                self._editor_default_var.set(cur)
            return

        def done(ok: bool, msg: str) -> None:
            if ok:
                # 本地同步 is_default 标记，不必整表刷新
                for e in self.editors:
                    e["is_default"] = e["name"].lower() == name.lower()

        self.run_action("config", "editor", name, ok_msg=f"全局默认编辑器：{name}", on_done=done)

    def add_editor(self) -> None:
        def submit(name: str, path: str) -> None:
            self.run_action(
                "editor-add", name, path, ok_msg=f"已添加编辑器：{name}",
                on_done=lambda ok, msg: self._refresh_editors() if ok else None,
            )

        EditorDialog(self, "添加编辑器", submit)

    def edit_editor(self, e: dict) -> None:
        def submit(name: str, path: str) -> None:
            # 名字不可改（置灰），只传 --path（--args 不传，保留原参数）
            self.run_action(
                "editor-edit", e["name"], "--path", path, ok_msg=f"已更新编辑器：{e['name']}",
                on_done=lambda ok, msg: self._refresh_editors() if ok else None,
            )

        EditorDialog(self, f"修改编辑器 · {e['name']}", submit, name=e["name"], path=e["path"])

    def remove_editor(self, e: dict) -> None:
        if not ask_yes_no(self, f"确定移出编辑器「{e['name']}」？", danger=True):
            return
        self.run_action(
            "editor-remove", e["name"], "-y", ok_msg=f"已移出编辑器：{e['name']}",
            on_done=lambda ok, msg: self._refresh_editors() if ok else None,
        )

    # ---------- 命令行（终端 + PATH） ----------

    def _change_terminal(self, label: str) -> None:
        value = self._terminal_map.get(label, "wt")
        self.config["terminal"] = value
        if self.run_action is not None:
            self.run_action("config", "terminal", value, ok_msg=f"新终端已切换为 {label}")

    def _render_path_state(self) -> None:
        if not self._exe_dir:
            self._path_label.configure(text="找不到 csman 可执行文件，PATH 设置不可用")
            self._path_status.configure(text="")
            self._path_button.configure(state="disabled")
            return
        self._path_label.configure(text=f"exe：{self._exe}")
        try:
            added = winenv.is_in_user_path(self._exe_dir)
        except Exception as err:
            self._path_status.configure(text=f"读取 PATH 失败：{err}")
            self._path_button.configure(state="disabled")
            return
        if added:
            self._path_status.configure(text="已在用户 PATH，新终端可直接运行 csman")
            self._path_button.configure(text="从 PATH 移除", state="normal")
        else:
            self._path_status.configure(text="未加入 PATH，加入后新终端可直接运行 csman")
            self._path_button.configure(text="加入 PATH", state="normal")

    def _toggle_path(self) -> None:
        try:
            added = winenv.is_in_user_path(self._exe_dir)
            if added:
                winenv.remove_from_user_path(self._exe_dir)
                msg = "已从用户 PATH 移除。新开的终端才会生效。"
            else:
                winenv.add_to_user_path(self._exe_dir)
                msg = "已加入用户 PATH。请新开一个终端，csman 命令才会生效。"
        except Exception as err:
            show_error(self, f"修改 PATH 失败：{err}")
            return
        winenv.broadcast_env_change()
        self._render_path_state()
        show_info(self, msg)

    # ---------- 备份与恢复 ----------

    def export_backup(self) -> None:
        path = filedialog.asksaveasfilename(
            parent=self, title="导出加密备份",
            defaultextension=".csmanbak",
            initialfile=backup_mod.default_name(),
            initialdir=str(Path.home()),
            filetypes=[("csman 备份", "*.csmanbak"), ("全部文件", "*.*")],
        )
        if not path:
            return

        def submit(password: str, hint: str) -> None:
            self.run_action(
                "backup", "-o", path, "--hint", hint,
                env={backup_mod.ENV_PASSWORD: password},
                ok_msg=f"已导出加密备份：{Path(path).name}",
            )

        BackupExportDialog(self, submit)

    def import_backup(self) -> None:
        path = filedialog.askopenfilename(
            parent=self, title="选择 csman 备份",
            filetypes=[("csman 备份", "*.csmanbak"), ("全部文件", "*.*")],
        )
        if not path:
            return
        try:
            info = backup_mod.read_info(path)
        except Exception as err:
            show_error(self, f"读取备份失败：{err}")
            return

        lines = [
            f"备份时间：{info['created_at'] or '未知'}",
            f"创建版本：csman {info['csman_version'] or '未知'}",
        ]
        if info["hint"]:
            lines.append(f"口令提示：{info['hint']}")
        if not ask_yes_no(
            self,
            "\n".join(lines) + "\n\n将覆盖当前配置并写回密码，继续？",
            danger=True,
        ):
            return

        def submit(password: str) -> None:
            def done(ok: bool, _msg: str) -> None:
                if ok and hasattr(self.master, "reload_projects"):
                    self.master.reload_projects()

            self.run_action(
                "restore", path, "-y",
                env={backup_mod.ENV_PASSWORD: password},
                ok_msg="恢复完成，已重新加载",
                on_done=done,
            )

        BackupRestoreDialog(self, submit)
