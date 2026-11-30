"""csman GUI 的全部弹窗。

FormDialog 是通用表单基类：子类只需声明字段列表和提交回调，
输入框生成、必填校验、目录/文件浏览、置顶等样板都在基类处理。
"""

from __future__ import annotations

import os
from tkinter import filedialog, messagebox

import customtkinter as ctk

from ..backend import load_connections_json, load_editors_json
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    TEXT,
)


def _make_modal(dialog: ctk.CTkToplevel) -> None:
    """让弹窗置顶、抢焦点并独占输入。

    Windows 下 Toplevel 默认会被主窗口盖住，必须显式 transient + topmost + lift。
    """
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
            if kind == "combo":
                entry = ctk.CTkComboBox(
                    self, values=combo_options.get(key, []), state="readonly",
                    fg_color=CARD, border_color=BORDER, text_color=TEXT,
                    button_color=CARD_HOVER, button_hover_color=BORDER,
                    dropdown_fg_color=CARD, dropdown_hover_color=CARD_HOVER,
                    dropdown_text_color=TEXT,
                )
                entry.pack(fill="x", padx=18)
                entry.set(value)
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
        messagebox.showwarning("csman", msg, parent=self)

    def _submit(self) -> None:
        values = {
            key: (
                bool(e.get())
                if isinstance(e, ctk.CTkCheckBox)
                else e.get().strip()
            )
            for key, e in self.entries.items()
        }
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
    """添加 / 修改站点，提交后 on_submit(name, url, desc)。"""

    def __init__(self, master, title: str, on_submit, name: str | None = None, url: str = "", desc: str = ""):
        super().__init__(
            master, title,
            lambda v: on_submit(v["name"], v["url"], v["desc"]),
            fields=[
                ("name", "站点名", name or "", "text"),
                ("url", "网址（如 http://192.168.1.5:8080）", url, "text"),
                ("desc", "描述（可空）", desc, "text"),
            ],
            required=("name", "url"),
            readonly=() if name is None else ("name",),
            size="420x280",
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
                ("desc", "描述（可空）", desc, "text"),
            ],
            required=("name", "path"),
            validate=lambda v: None if os.path.isdir(v["path"]) else f"目录不存在：{v['path']}",
            size="480x380",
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
    """全局设置弹窗：全局连接 + 编辑器管理（勾选＝全局默认编辑器）。"""

    def __init__(
        self,
        master,
        connections_list: list[dict] | None = None,
        editors_list: list[dict] | None = None,
        run_action=None,
    ):
        super().__init__(master)
        self.title("csman 设置")
        self.geometry("560x760")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.run_action = run_action
        self.connections = list(connections_list or [])
        self.editors = list(editors_list or [])

        # ---- 全局连接 ----
        head = ctk.CTkFrame(self, fg_color="transparent")
        head.pack(fill="x", padx=18, pady=(14, 0))
        ctk.CTkLabel(
            head, text="连接（全局）", font=ctk.CTkFont(size=14, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        ctk.CTkButton(
            head, width=26, height=24, text="＋", fg_color="transparent",
            border_width=1, border_color=BORDER, text_color=MUTED,
            hover_color=CARD_HOVER, command=self.add_connection,
        ).pack(side="right")
        ctk.CTkLabel(
            self, text="项目只保存连接名；修改会同步到所有引用项目",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=18)

        self._conn_query = ctk.StringVar()
        ctk.CTkEntry(
            self, textvariable=self._conn_query, height=32, corner_radius=8,
            placeholder_text="搜索连接名 / 地址 / 用户",
            fg_color=CARD, border_color=BORDER, text_color=TEXT,
            placeholder_text_color=MUTED,
        ).pack(fill="x", padx=18, pady=(8, 0))
        self._conn_query.trace_add("write", lambda *_: self._render_connections())

        self.connection_list_frame = ctk.CTkScrollableFrame(
            self, fg_color="transparent", height=190,
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.connection_list_frame.pack(fill="x", padx=18, pady=(4, 0))
        self._render_connections()

        ctk.CTkFrame(self, height=1, fg_color=BORDER).pack(
            fill="x", padx=18, pady=(12, 0)
        )

        # ---- 编辑器 ----
        head = ctk.CTkFrame(self, fg_color="transparent")
        head.pack(fill="x", padx=18, pady=(12, 0))
        ctk.CTkLabel(
            head, text="编辑器（勾选＝全局默认）",
            font=ctk.CTkFont(size=14, weight="bold"), text_color=TEXT, anchor="w",
        ).pack(side="left")
        ctk.CTkButton(
            head, width=26, height=24, text="＋", fg_color="transparent",
            border_width=1, border_color=BORDER, text_color=MUTED,
            hover_color=CARD_HOVER, command=self.add_editor,
        ).pack(side="right")
        ctk.CTkLabel(
            self, text="勾哪一个，csman open / 「编辑器打开」就用哪一个（立即生效）",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=18)

        # 所有勾选框共享一个变量，天然互斥：勾谁谁默认
        self._editor_default_var = ctk.StringVar(
            value=next((e["name"] for e in self.editors if e.get("is_default")), "")
        )

        self.editor_list_frame = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.editor_list_frame.pack(fill="both", expand=True, padx=18, pady=(4, 0))
        self._render_editors()

        ctk.CTkButton(
            self, text="关闭", width=100, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.destroy,
        ).pack(pady=12)
        _make_modal(self)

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
            messagebox.showerror("csman", f"刷新连接列表失败：{err}", parent=self)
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
        if not messagebox.askyesno(
            "csman",
            f"确定移出全局连接「{c['name']}」？\n密码也会删除；仍被项目引用时会失败。",
            parent=self,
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
            messagebox.showerror("csman", f"刷新编辑器列表失败：{err}", parent=self)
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
        if not messagebox.askyesno("csman", f"确定移出编辑器「{e['name']}」？"):
            return
        self.run_action(
            "editor-remove", e["name"], "-y", ok_msg=f"已移出编辑器：{e['name']}",
            on_done=lambda ok, msg: self._refresh_editors() if ok else None,
        )
