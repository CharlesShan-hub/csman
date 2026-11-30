"""csman GUI 主窗口（CustomTkinter）。

弹窗在 dialogs.py，子进程接口在 backend.py；本文件只负责主窗口的布局与动作。
"""

from __future__ import annotations

import os
import threading
from tkinter import messagebox

import customtkinter as ctk

from ..backend import cs_run as _cs, load_connections_json, load_editors_json, load_projects_json
from .dialogs import (
    ConnectionPickerDialog,
    EditorDialog,
    OpenDialog,
    ProjectDialog,
    SettingsDialog,
    SiteDialog,
    _ghost_button,
)

_ERROR_COLOR = "#e06c75"


class CsmanApp(ctk.CTk):
    def __init__(self) -> None:
        super().__init__()
        self.title("csman")
        self.geometry("980x680")
        self.minsize(760, 520)
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")

        self.projects: list[dict] = []
        self.selected_name: str | None = None
        self._load_seq = 0  # 后台加载序号：只应用最新一次的结果，防旧数据覆盖新数据

        self._build_statusbar()
        self._build_sidebar()
        self._build_detail()

        self.reload_projects()

    # ---------- 通用 ----------

    @staticmethod
    def _clear(frame: ctk.CTkFrame) -> None:
        for w in frame.winfo_children():
            w.destroy()

    def _set_status(self, text: str, error: bool = False) -> None:
        self.status_label.configure(text=text, text_color=_ERROR_COLOR if error else "gray")

    # ---------- 状态栏 ----------

    def _build_statusbar(self) -> None:
        bar = ctk.CTkFrame(self, height=28, corner_radius=0)
        bar.pack(side="bottom", fill="x")
        self.status_label = ctk.CTkLabel(
            bar, text="就绪", text_color="gray", anchor="w", font=ctk.CTkFont(size=12)
        )
        self.status_label.pack(fill="x", padx=12, pady=4)

    # ---------- 左侧：搜索 + 项目列表 ----------

    def _build_sidebar(self) -> None:
        self.sidebar = ctk.CTkFrame(self, width=280, corner_radius=0)
        self.sidebar.pack(side="left", fill="y")
        self.sidebar.pack_propagate(False)

        top = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        top.pack(fill="x", padx=12, pady=(12, 6))
        ctk.CTkLabel(top, text="⚡ csman", font=ctk.CTkFont(size=18, weight="bold")).pack(side="left")
        ctk.CTkButton(top, width=30, text="⟳", command=self.reload_projects).pack(side="right")
        ctk.CTkButton(
            top, width=30, text="⚙", fg_color="transparent", border_width=1,
            command=self.open_settings,
        ).pack(side="right", padx=(0, 6))

        self.search_var = ctk.StringVar()
        self.search_var.trace_add("write", lambda *_: self._render_project_list())
        ctk.CTkEntry(
            self.sidebar, placeholder_text="🔍 搜索项目...", textvariable=self.search_var
        ).pack(fill="x", padx=12, pady=(0, 8))

        ctk.CTkButton(
            self.sidebar, text="＋ 添加项目", height=30, command=self.open_add_project_dialog
        ).pack(fill="x", padx=12, pady=(0, 8))

        self.project_list = ctk.CTkScrollableFrame(self.sidebar, fg_color="transparent")
        self.project_list.pack(fill="both", expand=True, padx=6, pady=(0, 12))

    def reload_projects(self) -> None:
        """后台重新加载数据（保留当前选中项），完成后回主线程渲染，不冻结界面。"""
        seq = self._load_seq + 1
        self._load_seq = seq

        def worker():
            try:
                data = load_projects_json()
                err = None
            except Exception as e:
                data, err = [], e
            self.after(0, lambda: self._apply_projects(seq, data, err))

        threading.Thread(target=worker, daemon=True).start()

    def _apply_projects(self, seq: int, data: list[dict], err) -> None:
        if seq != self._load_seq:  # 过期结果（中途又触发了一次加载），丢弃
            return
        if err is not None:
            self.projects = []
            self.selected_name = None
            self._render_project_list()
            self._render_detail()
            self._set_status(f"加载失败：{err}", error=True)
            return
        self.projects = data
        if self.selected_name is not None and not any(
            p["name"] == self.selected_name for p in self.projects
        ):
            self.selected_name = None
        self._render_project_list()
        self._render_detail()

    def _render_project_list(self) -> None:
        self._clear(self.project_list)
        keyword = self.search_var.get().strip().lower()
        projects = [
            p
            for p in self.projects
            if not keyword
            or keyword in p["name"].lower()
            or keyword in (p["group"] or "").lower()
            or keyword in (p["description"] or "").lower()
        ]
        # csman project-list --json 已按分组排好序，GUI 不再自己排序

        if not projects:
            ctk.CTkLabel(
                self.project_list,
                text="没有匹配的项目" if keyword else "注册表为空\ncsman project-add <名字> <路径>",
                text_color="gray",
            ).pack(pady=20)
            return

        current_group: str | None = None
        for p in projects:
            if p["group"] != current_group:
                current_group = p["group"]
                ctk.CTkLabel(
                    self.project_list,
                    text=current_group or "未分组",
                    font=ctk.CTkFont(size=12, weight="bold"),
                    text_color="gray",
                    anchor="w",
                ).pack(fill="x", padx=(10, 0), pady=(10, 2))

            selected = self.selected_name == p["name"]
            btn = ctk.CTkButton(
                self.project_list,
                text=("● " if selected else "") + p["name"],
                anchor="w",
                fg_color=("gray75", "gray25") if selected else "transparent",
                text_color=("gray10", "gray90"),
                hover_color=("gray70", "gray30"),
                command=lambda pp=p: self.select_project(pp["name"]),
            )
            btn.pack(fill="x", padx=2, pady=1)

    # ---------- 右侧：详情面板 ----------

    def _build_detail(self) -> None:
        self.detail = ctk.CTkScrollableFrame(self, fg_color="transparent")
        self.detail.pack(side="left", fill="both", expand=True, padx=16, pady=12)

    def _selected_project(self) -> dict | None:
        for p in self.projects:
            if p["name"] == self.selected_name:
                return p
        return None

    def select_project(self, name: str) -> None:
        self.selected_name = name
        self._render_project_list()
        self._render_detail()

    def _render_detail(self) -> None:
        self._clear(self.detail)
        p = self._selected_project()
        if p is None:
            ctk.CTkLabel(self.detail, text="← 选择一个项目查看详情", text_color="gray").pack(expand=True)
            return

        head = ctk.CTkFrame(self.detail, fg_color="transparent")
        head.pack(fill="x")
        ctk.CTkLabel(head, text=p["name"], font=ctk.CTkFont(size=22, weight="bold"), anchor="w").pack(fill="x")
        sub = p["description"] or ""
        if p["group"]:
            sub = f"{sub} · {p['group']}" if sub else p["group"]
        if sub:
            ctk.CTkLabel(head, text=sub, text_color="gray", anchor="w").pack(fill="x")
        ctk.CTkLabel(
            head, text=p["path"], text_color="gray", font=ctk.CTkFont(size=12), anchor="w"
        ).pack(fill="x")
        if not os.path.isdir(p["path"]):
            ctk.CTkLabel(head, text="⚠ 项目目录不存在", text_color=_ERROR_COLOR, anchor="w").pack(fill="x")

        # ---- 脚本（一行三个按钮；没有脚本时整节不显示） ----
        scripts = p["scripts"]
        if scripts:
            ctk.CTkLabel(
                self.detail, text="脚本", font=ctk.CTkFont(size=14, weight="bold"), anchor="w"
            ).pack(fill="x", pady=(16, 4))
            for i in range(0, len(scripts), 3):
                row = ctk.CTkFrame(self.detail, fg_color="transparent")
                row.pack(fill="x", pady=2)
                for s in scripts[i : i + 3]:
                    ctk.CTkButton(
                        row, text=f"▶ {s['name']}", command=lambda ss=s: self.run_script(ss["name"])
                    ).pack(side="left", fill="x", expand=True, padx=2)

        # ---- 连接 ----
        self._section_header("连接", self.open_add_conn_dialog)
        conns = p["connections"]
        if conns:
            for c in conns:
                self._render_conn_row(c)
        else:
            ctk.CTkLabel(
                self.detail, text="还没有连接，点右上角 ＋ 添加", text_color="gray", anchor="w"
            ).pack(fill="x")

        # ---- 打开方式 ----
        self._open_default_var = ctk.StringVar(value=p.get("default_open", ""))
        self._section_header("打开方式（勾选＝默认）", self.open_add_open_dialog)
        opens = p["opens"]
        if opens:
            for t in opens:
                self._render_open_row(t)
        else:
            ctk.CTkLabel(
                self.detail, text="还没配置，点右上角 ＋ 添加（编辑器 + 目录）", text_color="gray", anchor="w"
            ).pack(fill="x")

        # ---- 站点 ----
        self._section_header("站点", self.open_add_site_dialog)
        sites = p["sites"]
        if sites:
            for s in sites:
                self._render_site_row(s)
        else:
            ctk.CTkLabel(
                self.detail, text="还没有站点，点右上角 ＋ 添加", text_color="gray", anchor="w"
            ).pack(fill="x")

        # ---- 底部操作 ----
        ops = ctk.CTkFrame(self.detail, fg_color="transparent")
        ops.pack(fill="x", pady=(16, 4))
        ctk.CTkButton(ops, text="编辑器打开", command=self.open_editor).pack(side="left")
        ctk.CTkButton(ops, text="打开目录", command=self.open_folder).pack(side="left", padx=8)
        ctk.CTkButton(ops, text="修改信息", command=self.open_edit_project_dialog).pack(side="left", padx=8)
        ctk.CTkButton(
            ops, text="移出项目", fg_color=("#b05555", "#8c3a3a"), hover_color=("#a04141", "#7c3030"),
            command=self.remove_project_action,
        ).pack(side="left")

    def _section_header(self, title: str, on_add) -> None:
        """节标题：左边粗体文字，右边一个 ＋ 添加按钮。"""
        head = ctk.CTkFrame(self.detail, fg_color="transparent")
        head.pack(fill="x", pady=(16, 4))
        ctk.CTkLabel(
            head, text=title, font=ctk.CTkFont(size=14, weight="bold"), anchor="w"
        ).pack(side="left")
        ctk.CTkButton(head, width=28, height=24, text="＋", command=on_add).pack(side="right")

    def _render_conn_row(self, c: dict) -> None:
        row = ctk.CTkFrame(self.detail, fg_color="transparent")
        row.pack(fill="x", pady=2)

        info = f"{c['user']}@" if c["user"] else ""
        info += c["host"] + (f":{c['port']}" if c["port"] else "")
        ctk.CTkLabel(row, text=f"{c['name']}  {info}", anchor="w").pack(
            side="left", fill="x", expand=True
        )

        # side="right" 从右往左排：✕ 复制密码 连接
        _ghost_button(row, "✕", lambda nn=c["name"]: self.remove_conn(nn)).pack(side="right")
        if c.get("has_password"):
            ctk.CTkButton(
                row, text="复制密码", width=80, fg_color="transparent",
                text_color=("gray10", "gray90"), hover_color=("gray70", "gray30"),
                command=lambda nn=c["name"]: self.copy_conn_password(nn),
            ).pack(side="right")
        ctk.CTkButton(
            row, text="连接", width=60, command=lambda nn=c["name"]: self.connect_ssh(nn)
        ).pack(side="right")

    def _render_site_row(self, s: dict) -> None:
        row = ctk.CTkFrame(self.detail, fg_color="transparent")
        row.pack(fill="x", pady=2)

        text = f"{s['name']}  {s['url']}"
        if s["description"]:
            text += f"   ({s['description']})"
        ctk.CTkLabel(row, text=text, anchor="w").pack(side="left", fill="x", expand=True)

        # side="right" 从右往左排：✕ ✎ 打开
        _ghost_button(row, "✕", lambda nn=s["name"]: self.remove_site(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda ss=s: self.edit_site(ss)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=60, command=lambda nn=s["name"]: self.open_site(nn)
        ).pack(side="right")

    def _render_open_row(self, t: dict) -> None:
        row = ctk.CTkFrame(self.detail, fg_color="transparent")
        row.pack(fill="x", pady=2)

        # 勾选 = 项目默认打开方式（互斥；底部「编辑器打开」按钮走它）
        ctk.CTkCheckBox(
            row, width=24, text="",
            variable=self._open_default_var, onvalue=t["name"], offvalue="",
            command=self._on_open_default_toggle,
        ).pack(side="left", padx=(0, 6))

        text = f"{t['name']}  {t['dir'] or '(项目根)'}"
        if t["editor"]:
            text += f"  · {t['editor']}"
        ctk.CTkLabel(row, text=text, anchor="w").pack(side="left", fill="x", expand=True)

        # side="right" 从右往左排：✕ ✎ 打开
        _ghost_button(row, "✕", lambda nn=t["name"]: self.remove_open(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda tt=t: self.edit_open(tt)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=60, command=lambda nn=t["name"]: self.open_with(nn)
        ).pack(side="right")

    # ---------- 动作（全部走 csman 命令） ----------

    def _do_action(self, *args: str, ok_msg: str, reload_on_success: bool = False, on_done=None) -> None:
        """后台线程执行一条 csman 动作命令，期间界面保持响应。

        完成后回主线程：状态栏显示结果，on_done(ok, msg) 可选回调，
        成功后可选自动刷新面板。
        """

        def worker():
            try:
                r = _cs(*args)
                ok = r.returncode == 0
                msg = ok_msg if ok else ((r.stderr or r.stdout).strip() or "命令执行失败")
            except FileNotFoundError as e:
                ok, msg = False, str(e)
            self.after(0, lambda: self._finish_action(ok, msg, reload_on_success, on_done))

        self._set_status(f"执行中：{args[0]}…")
        threading.Thread(target=worker, daemon=True).start()

    def _finish_action(self, ok: bool, msg: str, reload_on_success: bool, on_done) -> None:
        self._set_status(msg, error=not ok)
        if on_done is not None:
            on_done(ok, msg)
        if ok and reload_on_success:
            self.reload_projects()

    def _confirm_remove(self, prompt: str, *args: str, ok_msg: str) -> None:
        """确认后执行移出类命令并刷新（移出连接 / 站点 / 打开方式 / 项目共用）。"""
        if not messagebox.askyesno("csman", prompt):
            return
        self._do_action(*args, ok_msg=ok_msg, reload_on_success=True)

    def run_script(self, script_name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "run", self.selected_name, script_name,
            ok_msg=f"已在新窗口运行：{self.selected_name} · {script_name}",
        )

    def open_editor(self) -> None:
        if self.selected_name is None:
            return
        self._do_action("open", self.selected_name, ok_msg=f"已在编辑器打开：{self.selected_name}")

    def open_folder(self) -> None:
        if self.selected_name is None:
            return
        self._do_action("open", self.selected_name, "--folder", ok_msg=f"已打开目录：{self.selected_name}")

    def connect_ssh(self, conn_name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "ssh", self.selected_name, "--conn", conn_name,
            ok_msg=f"已在新窗口发起连接：{conn_name}",
        )

    def copy_conn_password(self, name: str) -> None:
        self._do_action(
            "connection-copy-password", name, ok_msg=f"密码已复制到剪贴板（{name}）"
        )

    def remove_conn(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定从项目移出连接「{name}」？\n不会删除全局连接",
            "project-connection-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出连接：{name}",
        )

    def open_add_conn_dialog(self) -> None:
        if self.selected_name is None:
            return
        try:
            available = load_connections_json()
        except Exception as e:
            self._set_status(f"读取全局连接失败：{e}", error=True)
            return
        project = next((p for p in self.projects if p["name"] == self.selected_name), None)
        attached = {c["name"].lower() for c in (project["connections"] if project else [])}
        options = [c for c in available if c["name"].lower() not in attached]
        if not options:
            self._set_status("没有可添加的全局连接，先在 ⚙ 设置里添加", error=True)
            return

        def pick(name: str) -> None:
            self._do_action(
                "project-connection-add", self.selected_name, name,
                ok_msg=f"已引用连接：{name}", reload_on_success=True,
            )

        ConnectionPickerDialog(self, options, pick)

    # ---------- 站点（全部走 csman 命令） ----------

    def open_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action("site", self.selected_name, name, ok_msg=f"已在浏览器打开：{name}")

    def remove_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出站点「{name}」？",
            "site-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出站点：{name}",
        )

    def open_add_site_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            self._do_action(
                "site-add", self.selected_name, name, url, "--desc", desc,
                ok_msg=f"已添加站点：{name}", reload_on_success=True,
            )

        SiteDialog(self, f"添加站点 · {self.selected_name}", submit)

    def edit_site(self, s: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            # 站点名不可改（name 置灰），只传 --url / --desc（空串=清除描述）
            self._do_action(
                "site-edit", self.selected_name, name, "--url", url, "--desc", desc,
                ok_msg=f"已更新站点：{name}", reload_on_success=True,
            )

        SiteDialog(
            self, f"修改站点 · {s['name']}", submit,
            name=s["name"], url=s["url"], desc=s["description"],
        )

    # ---------- 打开方式（全部走 csman 命令） ----------

    def open_with(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "open", self.selected_name, name, ok_msg=f"已用「{name}」方式打开：{self.selected_name}"
        )

    def _on_open_default_toggle(self) -> None:
        if self.selected_name is None:
            return
        name = self._open_default_var.get()
        if name:
            args = ("open-default", self.selected_name, name)
            msg = f"项目默认打开方式：{name}"
        else:
            args = ("open-default", self.selected_name, "--clear")
            msg = "已清除项目默认打开方式"
        # 失败时（比如项目没这个打开方式）把勾选状态弹回真实值
        self._do_action(*args, ok_msg=msg, on_done=lambda ok, m: self.reload_projects() if not ok else None)

    def remove_open(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出打开方式「{name}」？",
            "open-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出打开方式：{name}",
        )

    def _editor_names(self) -> list[str]:
        """编辑器注册表里的名字（下拉列表用）；读取失败就给空列表。"""
        try:
            return [e["name"] for e in load_editors_json()]
        except Exception:
            return []

    def open_add_open_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, editor: str, directory: str) -> None:
            self._do_action(
                "open-add", self.selected_name, name, "--editor", editor, "--dir", directory,
                ok_msg=f"已添加打开方式：{name}", reload_on_success=True,
            )

        OpenDialog(
            self, f"添加打开方式 · {self.selected_name}", submit,
            editor_names=self._editor_names(),
        )

    def edit_open(self, t: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, editor: str, directory: str) -> None:
            # 打开方式名不可改（置灰）；空编辑器 = 清除（回全局默认）
            self._do_action(
                "open-edit", self.selected_name, name, "--editor", editor, "--dir", directory,
                ok_msg=f"已更新打开方式：{name}", reload_on_success=True,
            )

        OpenDialog(
            self, f"修改打开方式 · {t['name']}", submit,
            name=t["name"], editor=t["editor"], directory=t["dir"],
            editor_names=self._editor_names(),
        )

    # ---------- 设置 ----------

    def open_settings(self) -> None:
        try:
            conns = load_connections_json()
            eds = load_editors_json()
        except Exception as e:
            self._set_status(f"读取设置数据失败：{e}", error=True)
            return

        def run_action(*args: str, ok_msg: str = "设置已更新", on_done=None) -> None:
            self._do_action(*args, ok_msg=ok_msg, on_done=on_done)

        SettingsDialog(self, connections_list=conns, editors_list=eds, run_action=run_action)

    # ---------- 项目管理（增删改） ----------

    def open_add_project_dialog(self) -> None:
        def submit(name: str, path: str, group: str, desc: str) -> None:
            def done(ok: bool, m: str) -> None:
                if ok:
                    self.selected_name = name
                    self.reload_projects()

            self._do_action(
                "project-add", name, path, "--group", group, "--desc", desc,
                ok_msg=f"已注册项目：{name}", on_done=done,
            )

        ProjectDialog(self, "添加项目", submit)

    def open_edit_project_dialog(self) -> None:
        p = self._selected_project()
        if p is None:
            return
        old_name = p["name"]

        def submit(name: str, path: str, group: str, desc: str) -> None:
            def done(ok: bool, m: str) -> None:
                if ok:
                    self.selected_name = name  # 可能改了名
                    self.reload_projects()

            self._do_action(
                "project-edit", old_name,
                "--name", name, "--path", path, "--group", group, "--desc", desc,
                ok_msg=f"已更新项目：{name}", on_done=done,
            )

        ProjectDialog(
            self, f"修改项目 · {old_name}", submit,
            name=old_name, path=p["path"], group=p["group"], desc=p["description"],
        )

    def remove_project_action(self) -> None:
        p = self._selected_project()
        if p is None:
            return
        self._confirm_remove(
            f"确定移出项目「{p['name']}」？\n\n不影响项目文件本身；\n凭据管理器里的密码不会删除（可用 csman secret delete 清理）",
            "project-remove", p["name"], "-y",
            ok_msg=f"已移出项目：{p['name']}",
        )


def launch() -> None:
    CsmanApp().mainloop()
