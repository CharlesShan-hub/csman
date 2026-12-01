"""csman GUI 主窗口（CustomTkinter）。

弹窗在 dialogs.py，子进程接口在 backend.py；本文件只负责主窗口的布局与动作。
"""

from __future__ import annotations

import json
import os
import tempfile
import threading
import tkinter as tk
import webbrowser
from collections import Counter
from pathlib import Path

import customtkinter as ctk

from .. import __version__
from ..assets import build_ico, resolve_logo
from ..backend import (
    cs_run as _cs,
    load_config_json,
    load_connections_json,
    load_editors_json,
    load_health_json,
    load_projects_json,
)
from ..winenv import hide_own_console
from .dialogs import (
    ConnectionPickerDialog,
    DatabaseDialog,
    HealthDialog,
    OpenDialog,
    ProjectDialog,
    SecretDialog,
    SettingsDialog,
    SiteDialog,
    _ghost_button,
)
from .message import ask_yes_no, show_info
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    CARD_RADIUS,
    DANGER,
    DANGER_HOVER,
    DANGER_SOFT,
    GITHUB_URL,
    MUTED,
    SELECTED,
    SIDEBAR,
    SIDEBAR_WIDTH,
    TEXT,
)


class CsmanApp(ctk.CTk):
    def __init__(self) -> None:
        super().__init__()
        self.title("csman")
        self.geometry("1060x720")
        self.minsize(820, 560)
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")
        self.configure(fg_color=BG)

        self.projects: list[dict] = []
        self.selected_name: str | None = None
        self._load_seq = 0  # 后台加载序号：只应用最新一次的结果，防旧数据覆盖新数据
        self._search_after_id: str | None = None
        self._project_buttons: dict[str, ctk.CTkButton] = {}
        self._detail_cache: dict[str, ctk.CTkFrame] = {}
        self._detail_sigs: dict[str, str] = {}
        self._detail_current: ctk.CTkFrame | None = None

        self._build_statusbar()
        self._build_sidebar()
        self._build_detail()

        self._logo_ico: str | None = None
        self.apply_logo()

        self.reload_projects()

    # ---------- 通用 ----------

    @staticmethod
    def _clear(frame: ctk.CTkFrame) -> None:
        for w in frame.winfo_children():
            w.destroy()

    @staticmethod
    def _signature(p: dict) -> str:
        return json.dumps(p, sort_keys=True, ensure_ascii=False)

    def _set_status(self, text: str, error: bool = False) -> None:
        self.status_label.configure(
            text=f"● {text}", text_color=DANGER if error else MUTED
        )

    def _open_github(self) -> None:
        webbrowser.open(GITHUB_URL)
        self._set_status("已在浏览器打开 GitHub 仓库")

    def apply_logo(self, name: str | None = None) -> None:
        """应用窗口图标。

        必须走 iconbitmap（原生 .ico）：CustomTkinter 会在窗口创建 200ms 后
        用自带蓝色图标覆盖标题栏，只有调用过 iconbitmap 才会跳过这次覆盖。
        """
        try:
            if name is None:
                name = str(load_config_json().get("logo") or "")
            path = resolve_logo(name)
            if path is None:
                return
            ico = Path(tempfile.gettempdir()) / "csman-logo.ico"
            build_ico(ico, path.stem)
            self._logo_ico = str(ico)
            self.iconbitmap(self._logo_ico)  # 当前窗口，并阻止 CustomTkinter 覆盖
            self.iconbitmap(default=self._logo_ico)  # 之后新开的窗口
            for child in self.winfo_children():  # 已打开的弹窗也立即换掉
                if isinstance(child, tk.Toplevel):
                    try:
                        child.iconbitmap(self._logo_ico)
                    except Exception:
                        pass
        except Exception:
            pass  # 图标只是装饰，失败不影响使用

    # ---------- 体检 ----------

    def check_health(self) -> None:
        self._set_status("体检中…")

        def worker():
            try:
                result, err = load_health_json(), None
            except Exception as e:
                result, err = None, e
            self.after(0, lambda: self._show_health(result, err))

        threading.Thread(target=worker, daemon=True).start()

    def _show_health(self, result, err) -> None:
        if err is not None:
            self._set_status(f"体检失败：{err}", error=True)
            return
        self._set_status(
            f"体检完成：{result['errors']} 个错误，{result['warnings']} 个提示"
        )
        if not result["items"]:
            show_info(
                self,
                f"检查了 {result['projects']} 个项目，没有发现失效项。",
                title="csman 体检",
            )
            return
        HealthDialog(self, result, on_locate=self._locate_project)

    def _locate_project(self, name: str) -> None:
        self.select_project(name)
        self._set_status(f"已定位项目：{name}")

    # ---------- 状态栏 ----------

    def _build_statusbar(self) -> None:
        bar = ctk.CTkFrame(self, height=28, corner_radius=0, fg_color=SIDEBAR)
        bar.pack(side="bottom", fill="x")
        self.status_label = ctk.CTkLabel(
            bar, text="● 就绪", text_color=MUTED, anchor="w", font=ctk.CTkFont(size=12)
        )
        self.status_label.pack(fill="x", padx=14, pady=4)

    # ---------- 左侧：搜索 + 项目列表 ----------

    def _build_sidebar(self) -> None:
        self.sidebar = ctk.CTkFrame(self, width=SIDEBAR_WIDTH, corner_radius=0, fg_color=SIDEBAR)
        self.sidebar.pack(side="left", fill="y")
        self.sidebar.pack_propagate(False)

        top = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        top.pack(fill="x", padx=14, pady=(14, 2))
        ctk.CTkLabel(
            top, text="csman", font=ctk.CTkFont(size=20, weight="bold"), text_color=TEXT
        ).pack(side="left")
        ctk.CTkLabel(
            top, text=f"v{__version__}", font=ctk.CTkFont(size=11), text_color=MUTED
        ).pack(side="left", padx=(6, 0), pady=(5, 0))

        ctk.CTkButton(
            top, width=30, height=28, text="⚙", fg_color="transparent", border_width=1,
            border_color=BORDER, text_color=MUTED, hover_color=CARD_HOVER,
            command=self.open_settings,
        ).pack(side="right")
        ctk.CTkButton(
            top, width=30, height=28, text="⟳", fg_color="transparent", border_width=1,
            border_color=BORDER, text_color=MUTED, hover_color=CARD_HOVER,
            command=self.reload_projects,
        ).pack(side="right", padx=(0, 6))
        ctk.CTkButton(
            top, width=30, height=28, text="🩺", fg_color="transparent", border_width=1,
            border_color=BORDER, text_color=MUTED, hover_color=CARD_HOVER,
            command=self.check_health,
        ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            self.sidebar, text="项目环境管理器", font=ctk.CTkFont(size=11),
            text_color=MUTED, anchor="w",
        ).pack(fill="x", padx=14, pady=(0, 12))

        self.search_var = ctk.StringVar()
        self.search_var.trace_add("write", self._on_search_change)
        ctk.CTkEntry(
            self.sidebar, placeholder_text="🔍 搜索项目...", textvariable=self.search_var,
            height=32, corner_radius=8, fg_color=CARD, border_color=BORDER,
            text_color=TEXT, placeholder_text_color=MUTED,
        ).pack(fill="x", padx=14, pady=(0, 8))

        ctk.CTkButton(
            self.sidebar, text="＋ 添加项目", height=34, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=13, weight="bold"),
            command=self.open_add_project_dialog,
        ).pack(fill="x", padx=14, pady=(0, 8))

        footer = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        footer.pack(side="bottom", fill="x", padx=14, pady=(4, 10))
        ctk.CTkButton(
            footer, text="GitHub ↗", height=26, fg_color="transparent",
            text_color=MUTED, hover_color=CARD_HOVER, anchor="w",
            font=ctk.CTkFont(size=12), command=self._open_github,
        ).pack(side="left")
        ctk.CTkFrame(self.sidebar, height=1, fg_color=BORDER).pack(
            side="bottom", fill="x", padx=14
        )

        self.project_list = ctk.CTkScrollableFrame(
            self.sidebar, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.project_list.pack(fill="both", expand=True, padx=6, pady=(0, 6))

    def _on_search_change(self, *_args) -> None:
        if self._search_after_id is not None:
            self.after_cancel(self._search_after_id)
        self._search_after_id = self.after(150, self._run_search)

    def _run_search(self) -> None:
        self._search_after_id = None
        self._render_project_list()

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
        if self._search_after_id is not None:
            self.after_cancel(self._search_after_id)
            self._search_after_id = None
        if err is not None:
            self.projects = []
            self.selected_name = None
        else:
            self.projects = data
            if self.selected_name is not None and not any(
                p["name"] == self.selected_name for p in self.projects
            ):
                self.selected_name = None

        self._prune_detail_cache()
        self._render_project_list()
        self._render_detail()
        if err is not None:
            self._set_status(f"加载失败：{err}", error=True)

    def _prune_detail_cache(self) -> None:
        """数据变了才销毁对应详情缓存，未变化的面板继续复用。"""
        signatures = {p["name"]: self._signature(p) for p in self.projects}
        for name in list(self._detail_cache):
            if signatures.get(name) == self._detail_sigs.get(name):
                continue
            frame = self._detail_cache.pop(name)
            self._detail_sigs.pop(name, None)
            if frame is self._detail_current:
                self._detail_current = None
            frame.destroy()

    def _render_project_list(self) -> None:
        self._clear(self.project_list)
        self._project_buttons = {}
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
                text_color=MUTED, font=ctk.CTkFont(size=12),
            ).pack(pady=24)
            return

        counts = Counter(p["group"] or "" for p in projects)
        current_group: str | None = None
        for p in projects:
            if p["group"] != current_group:
                current_group = p["group"]
                ctk.CTkLabel(
                    self.project_list,
                    text=f"{current_group or '未分组'}   {counts[current_group or '']}",
                    font=ctk.CTkFont(size=11, weight="bold"),
                    text_color=MUTED,
                    anchor="w",
                ).pack(fill="x", padx=14, pady=(12, 4))

            btn = ctk.CTkButton(
                self.project_list,
                text=f"  {p['name']}",
                height=32,
                corner_radius=8,
                anchor="w",
                fg_color="transparent",
                text_color=MUTED,
                hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=13),
                command=lambda pp=p: self.select_project(pp["name"]),
            )
            btn.pack(fill="x", padx=8, pady=1)
            self._project_buttons[p["name"]] = btn
            self._style_project_button(btn, self.selected_name == p["name"])

    @staticmethod
    def _style_project_button(btn: ctk.CTkButton, selected: bool) -> None:
        btn.configure(
            fg_color=SELECTED if selected else "transparent",
            text_color=TEXT if selected else MUTED,
        )

    # ---------- 右侧：详情面板 ----------

    def _build_detail(self) -> None:
        self.detail = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.detail.pack(side="left", fill="both", expand=True, padx=(8, 16), pady=12)
        self._empty_frame = ctk.CTkFrame(self.detail, fg_color="transparent")
        ctk.CTkLabel(
            self._empty_frame, text="← 选择一个项目查看详情",
            text_color=MUTED, font=ctk.CTkFont(size=13),
        ).pack(pady=80)

    def _selected_project(self) -> dict | None:
        for p in self.projects:
            if p["name"] == self.selected_name:
                return p
        return None

    def select_project(self, name: str) -> None:
        if self.selected_name == name:
            return
        old = self.selected_name
        self.selected_name = name
        if old is not None and old in self._project_buttons:
            self._style_project_button(self._project_buttons[old], False)
        if name in self._project_buttons:
            self._style_project_button(self._project_buttons[name], True)
        self._render_detail()

    def _render_detail(self) -> None:
        if self._detail_current is not None:
            self._detail_current.pack_forget()
            self._detail_current = None
        self._empty_frame.pack_forget()

        p = self._selected_project()
        if p is None:
            self._empty_frame.pack(fill="both", expand=True)
            return

        name = p["name"]
        sig = self._signature(p)
        frame = self._detail_cache.get(name)
        if frame is not None and self._detail_sigs.get(name) != sig:
            frame.destroy()
            self._detail_cache.pop(name, None)
            self._detail_sigs.pop(name, None)
            frame = None
        if frame is None:
            frame = ctk.CTkFrame(self.detail, fg_color="transparent")
            self._build_detail_content(frame, p)
            self._detail_cache[name] = frame
            self._detail_sigs[name] = sig

        frame.pack(fill="both", expand=True)
        self._detail_current = frame
        try:
            self.detail._parent_canvas.yview_moveto(0)
        except Exception:
            pass

    def _card(self, parent) -> ctk.CTkFrame:
        card = ctk.CTkFrame(parent, fg_color=CARD, corner_radius=CARD_RADIUS)
        card.pack(fill="x", pady=(0, 10))
        return card

    def _section(self, parent, title: str, on_add=None, count: int | None = None) -> ctk.CTkFrame:
        """卡片式分区：标题 + 数量 + 可选 ＋，返回内容容器。"""
        card = self._card(parent)
        head = ctk.CTkFrame(card, fg_color="transparent")
        head.pack(fill="x", padx=16, pady=(12, 8))
        ctk.CTkLabel(
            head, text=title, font=ctk.CTkFont(size=14, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        if count is not None:
            ctk.CTkLabel(
                head, text=str(count), font=ctk.CTkFont(size=11), text_color=MUTED
            ).pack(side="left", padx=(6, 0))
        if on_add is not None:
            ctk.CTkButton(
                head, width=26, height=24, text="＋", fg_color="transparent",
                border_width=1, border_color=BORDER, text_color=MUTED,
                hover_color=CARD_HOVER, command=on_add,
            ).pack(side="right")
        body = ctk.CTkFrame(card, fg_color="transparent")
        body.pack(fill="x", padx=16, pady=(0, 14))
        return body

    @staticmethod
    def _empty(body, text: str) -> None:
        ctk.CTkLabel(
            body, text=text, text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        ).pack(fill="x", pady=(2, 4))

    def _primary_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"), command=command,
        )

    def _secondary_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=command,
        )

    def _danger_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=DANGER_SOFT, hover_color=DANGER_HOVER, text_color=DANGER,
            font=ctk.CTkFont(size=12), command=command,
        )

    def _build_detail_content(self, frame: ctk.CTkFrame, p: dict) -> None:
        # ---- 顶部项目卡 ----
        card = self._card(frame)
        inner = ctk.CTkFrame(card, fg_color="transparent")
        inner.pack(fill="x", padx=18, pady=16)

        title = ctk.CTkFrame(inner, fg_color="transparent")
        title.pack(fill="x")
        ctk.CTkLabel(
            title, text=p["name"], font=ctk.CTkFont(size=22, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        if p["group"]:
            ctk.CTkLabel(
                title, text=f"  {p['group']}  ", fg_color=SELECTED, corner_radius=6,
                text_color=ACCENT, font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(10, 0), pady=(4, 0))
        if not os.path.isdir(p["path"]):
            ctk.CTkLabel(
                title, text="  目录不存在", text_color=DANGER,
                font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(8, 0), pady=(4, 0))
        if p["description"]:
            desc_label = ctk.CTkLabel(
                inner, text=p["description"], text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w", justify="left",
            )
            desc_label.pack(fill="x", pady=(6, 0))
            inner.bind(
                "<Configure>",
                lambda e, lb=desc_label: lb.configure(wraplength=max(240, e.width - 40)),
                add="+",
            )
        ctk.CTkLabel(
            inner, text=p["path"], text_color=MUTED,
            font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", pady=(4, 0))

        ops = ctk.CTkFrame(inner, fg_color="transparent")
        ops.pack(fill="x", pady=(12, 0))
        self._primary_button(ops, "编辑器打开", self.open_editor).pack(side="left")
        self._secondary_button(ops, "打开目录", self.open_folder).pack(side="left", padx=8)
        ctk.CTkButton(
            ops, text="修改信息", width=92, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self.open_edit_project_dialog,
        ).pack(side="left")
        self._danger_button(ops, "移出项目", self.remove_project_action).pack(
            side="right"
        )

        # ---- 脚本 ----
        scripts = p["scripts"]
        body = self._section(frame, "脚本", None, len(scripts))
        if scripts:
            # 先让项目卡和其余分区立刻显示，脚本网格等这一帧画完再填
            ctk.CTkLabel(
                body, text="加载脚本…", text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=2)
            frame.after(16, lambda b=body, ss=scripts: self._fill_scripts(b, ss))
        else:
            self._empty(body, "在 justfile 里添加 recipe 后会自动出现")

        # ---- 连接 ----
        conns = p["connections"]
        body = self._section(frame, "连接", self.open_add_conn_dialog, len(conns))
        if conns:
            for c in conns:
                self._render_conn_row(body, c)
        else:
            self._empty(body, "还没有连接 · 点右上角 ＋ 从全局连接选择")

        # ---- 数据库 ----
        dbs = p["databases"]
        body = self._section(frame, "数据库", self.open_add_db_dialog, len(dbs))
        if dbs:
            for d in dbs:
                self._render_db_row(body, d)
        else:
            self._empty(body, "还没有数据库备忘 · 点右上角 ＋ 记录地址 / 账号 / 密码")

        # ---- 链接 ----
        sites = p["sites"]
        body = self._section(frame, "链接", self.open_add_site_dialog, len(sites))
        if sites:
            for s in sites:
                self._render_site_row(body, s)
        else:
            self._empty(body, "还没有链接 · 点右上角 ＋ 添加网址 / 文档 / 仓库")

        # ---- 密钥 ----
        secrets_list = p["secrets"]
        body = self._section(frame, "密钥", self.open_add_secret_dialog, len(secrets_list))
        if secrets_list:
            for key, s in secrets_list.items():
                self._render_secret_row(body, key, s)
        else:
            self._empty(body, "还没有密钥 · 点右上角 ＋ 记录密码，一键复制")

        # ---- 打开方式 ----
        opens = p["opens"]
        body = self._section(frame, "打开方式", self.open_add_open_dialog, len(opens))
        if opens:
            ctk.CTkLabel(
                body, text="勾选一项作为项目默认打开方式", text_color=MUTED,
                font=ctk.CTkFont(size=11), anchor="w",
            ).pack(fill="x", pady=(0, 2))
            default_var = ctk.StringVar(value=p.get("default_open", ""))
            for t in opens:
                self._render_open_row(body, t, default_var)
        else:
            self._empty(body, "还没配置 · 点右上角 ＋ 添加（编辑器 + 目录）")

    def _fill_scripts(self, body: ctk.CTkFrame, scripts: list[dict]) -> None:
        try:
            if not body.winfo_exists():
                return
        except Exception:
            return
        self._clear(body)
        grid = ctk.CTkFrame(body, fg_color="transparent")
        grid.pack(fill="x")
        for col in range(3):
            grid.grid_columnconfigure(col, weight=1, uniform="script")
        for i, s in enumerate(scripts):
            ctk.CTkButton(
                grid, text=f"▶  {s['name']}", height=30, corner_radius=8,
                anchor="w", fg_color="transparent", border_width=1,
                border_color=BORDER, text_color=TEXT, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12),
                command=lambda ss=s: self.run_script(ss["name"]),
            ).grid(row=i // 3, column=i % 3, sticky="ew", padx=3, pady=3)

    def _render_conn_row(self, parent, c: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda nn=c["name"]: self.remove_conn(nn)).pack(side="right")
        if c.get("has_password"):
            ctk.CTkButton(
                row, text="复制密码", width=80, height=28, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=MUTED, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12),
                command=lambda nn=c["name"]: self.copy_conn_password(nn),
            ).pack(side="right", padx=(0, 6))
        ctk.CTkButton(
            row, text="连接", width=64, height=28, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"),
            command=lambda nn=c["name"]: self.connect_ssh(nn),
        ).pack(side="right", padx=(0, 6))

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

    def _render_site_row(self, parent, s: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda nn=s["name"]: self.remove_site(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda ss=s: self.edit_site(ss)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"),
            command=lambda nn=s["name"]: self.open_site(nn),
        ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            row, text=s["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).pack(side="left")
        info = s["url"] + (f"  ·  {s['description']}" if s["description"] else "")
        ctk.CTkLabel(
            row, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(side="left", padx=(8, 0), fill="x", expand=True)

    def _render_db_row(self, parent, d: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda nn=d["name"]: self.remove_db(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda dd=d: self.edit_db(dd)).pack(side="right")
        if d.get("has_password"):
            ctk.CTkButton(
                row, text="复制密码", width=80, height=28, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=MUTED, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12),
                command=lambda nn=d["name"]: self.copy_db_password(nn),
            ).pack(side="right", padx=(0, 6))
        ctk.CTkButton(
            row, text="复制地址", width=80, height=28, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=MUTED, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12),
            command=lambda nn=d["name"]: self.copy_db_address(nn),
        ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            row, text=d["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).pack(side="left")
        parts = [x for x in (d["kind"], d["address"], d["username"], d["note"]) if x]
        ctk.CTkLabel(
            row, text="  ·  ".join(parts), text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(side="left", padx=(8, 0), fill="x", expand=True)

    def _render_secret_row(self, parent, key: str, s: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda kk=key: self.remove_secret(kk)).pack(side="right")
        _ghost_button(row, "✎", lambda kk=key, ss=s: self.edit_secret(kk, ss)).pack(side="right")
        if s.get("has_value"):
            ctk.CTkButton(
                row, text="复制密码", width=80, height=28, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=MUTED, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12),
                command=lambda kk=key: self.copy_secret(kk),
            ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            row, text=key, text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).pack(side="left")
        status = "已设置" if s.get("has_value") else "未设置"
        info = f"{s['description']}  ·  {status}" if s["description"] else status
        ctk.CTkLabel(
            row, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(side="left", padx=(8, 0), fill="x", expand=True)

    def _render_open_row(self, parent, t: dict, default_var: ctk.StringVar) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        ctk.CTkCheckBox(
            row, width=22, text="", variable=default_var,
            onvalue=t["name"], offvalue="",
            checkbox_width=18, checkbox_height=18,
            border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
            command=lambda v=default_var: self._on_open_default_toggle(v),
        ).pack(side="left", padx=(0, 8))

        _ghost_button(row, "✕", lambda nn=t["name"]: self.remove_open(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda tt=t: self.edit_open(tt)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"),
            command=lambda nn=t["name"]: self.open_with(nn),
        ).pack(side="right", padx=(0, 6))

        ctk.CTkLabel(
            row, text=t["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).pack(side="left")
        info = t["dir"] or "(项目根)"
        if t["editor"]:
            info += f"  ·  {t['editor']}"
        ctk.CTkLabel(
            row, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(side="left", padx=(8, 0), fill="x", expand=True)

    # ---------- 动作（全部走 csman 命令） ----------

    def _do_action(
        self, *args: str, ok_msg: str, reload_on_success: bool = False,
        on_done=None, env: dict[str, str] | None = None,
    ) -> None:
        """后台线程执行一条 csman 动作命令，期间界面保持响应。

        env 用于传口令等敏感参数，避免出现在命令行里。
        完成后回主线程：状态栏显示结果，on_done(ok, msg) 可选回调，
        成功后可选自动刷新面板。
        """

        def worker():
            try:
                r = _cs(*args, env=env)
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
        """确认后执行移出类命令并刷新（移出连接 / 链接 / 密钥 / 打开方式 / 项目共用）。"""
        if not ask_yes_no(self, prompt, danger=True):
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

    # ---------- 链接（全部走 csman 命令） ----------

    def open_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action("site", self.selected_name, name, ok_msg=f"已在浏览器打开：{name}")

    def remove_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出链接「{name}」？",
            "site-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出链接：{name}",
        )

    def open_add_site_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            self._do_action(
                "site-add", self.selected_name, name, url, "--desc", desc,
                ok_msg=f"已添加链接：{name}", reload_on_success=True,
            )

        SiteDialog(self, f"添加链接 · {self.selected_name}", submit)

    def edit_site(self, s: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            # 链接名不可改（name 置灰），只传 --url / --desc（空串=清除描述）
            self._do_action(
                "site-edit", self.selected_name, name, "--url", url, "--desc", desc,
                ok_msg=f"已更新链接：{name}", reload_on_success=True,
            )

        SiteDialog(
            self, f"修改链接 · {s['name']}", submit,
            name=s["name"], url=s["url"], desc=s["description"],
        )

    # ---------- 数据库备忘（全部走 csman 命令） ----------

    def copy_db_address(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "db-copy-address", self.selected_name, name,
            ok_msg=f"数据库地址已复制（{name}）",
        )

    def copy_db_password(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "db-copy-password", self.selected_name, name,
            ok_msg=f"数据库密码已复制（{name}）",
        )

    def remove_db(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出数据库备忘「{name}」？\n密码也会一起删除",
            "db-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出数据库备忘：{name}",
        )

    def open_add_db_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name, kind, host, port, database, username, note, password, _clear):
            args = [
                "db-add", self.selected_name, name,
                "--kind", kind, "--host", host, "--database", database,
                "--user", username, "--note", note, "--password", password,
            ]
            if port:
                args += ["--port", port]
            self._do_action(
                *args, ok_msg=f"已添加数据库备忘：{name}", reload_on_success=True,
            )

        DatabaseDialog(self, f"添加数据库备忘 · {self.selected_name}", submit)

    def edit_db(self, d: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name, kind, host, port, database, username, note, password, clear):
            # 名字不可改；port 传 0 = 清除；密码留空 = 不修改
            args = [
                "db-edit", self.selected_name, name,
                "--kind", kind, "--host", host, "--port", port or "0",
                "--database", database, "--user", username, "--note", note,
            ]
            if clear:
                args += ["--password", ""]
            elif password:
                args += ["--password", password]
            self._do_action(
                *args, ok_msg=f"已更新数据库备忘：{name}", reload_on_success=True,
            )

        DatabaseDialog(
            self, f"修改数据库备忘 · {d['name']}", submit,
            name=d["name"], kind=d["kind"], host=d["host"],
            port=str(d["port"] or ""), database=d["database"],
            username=d["username"], note=d["note"],
        )

    # ---------- 密钥（全部走 csman 命令） ----------

    def copy_secret(self, key: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "secret", "copy", self.selected_name, key,
            ok_msg=f"密码已复制（{key}）",
        )

    def remove_secret(self, key: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移除密钥「{key}」？\n密码也会一起删除",
            "secret", "remove", self.selected_name, key, "-y",
            ok_msg=f"已移除密钥：{key}",
        )

    def open_add_secret_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(key, desc, value, _clear):
            self._do_action(
                "secret", "add", self.selected_name, key,
                "--desc", desc, "--value", value,
                ok_msg=f"已添加密钥：{key}", reload_on_success=True,
            )

        SecretDialog(self, f"添加密钥 · {self.selected_name}", submit)

    def edit_secret(self, key: str, s: dict) -> None:
        if self.selected_name is None:
            return

        def submit(k, desc, value, clear):
            args = ["secret", "edit", self.selected_name, key, "--desc", desc]
            if clear:
                args.append("--clear")
            elif value:
                args += ["--value", value]
            self._do_action(
                *args, ok_msg=f"已更新密钥：{key}", reload_on_success=True,
            )

        SecretDialog(
            self, f"修改密钥 · {key}", submit,
            key=key, desc=s["description"],
        )

    # ---------- 打开方式（全部走 csman 命令） ----------

    def open_with(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "open", self.selected_name, name, ok_msg=f"已用「{name}」方式打开：{self.selected_name}"
        )

    def _on_open_default_toggle(self, default_var: ctk.StringVar) -> None:
        if self.selected_name is None:
            return
        name = default_var.get()
        if name:
            args = ("open-default", self.selected_name, name)
            msg = f"项目默认打开方式：{name}"
        else:
            args = ("open-default", self.selected_name, "--clear")
            msg = "已清除项目默认打开方式"
        # 成功或失败都重新加载：成功时同步缓存，失败时把勾选状态弹回真实值
        self._do_action(
            *args, ok_msg=msg,
            reload_on_success=True,
            on_done=lambda ok, m: self.reload_projects() if not ok else None,
        )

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
            cfg = load_config_json()
        except Exception as e:
            self._set_status(f"读取设置数据失败：{e}", error=True)
            return

        def run_action(
            *args: str, ok_msg: str = "设置已更新", on_done=None,
            env: dict[str, str] | None = None,
        ) -> None:
            self._do_action(*args, ok_msg=ok_msg, on_done=on_done, env=env)

        SettingsDialog(
            self, connections_list=conns, editors_list=eds,
            run_action=run_action, config=cfg,
            logo=str(cfg.get("logo") or ""), on_logo_change=self.apply_logo,
        )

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
    hide_own_console()  # 双击 exe 时不留下黑色控制台窗口
    CsmanApp().mainloop()
