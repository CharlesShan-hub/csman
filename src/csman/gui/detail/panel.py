"""详情面板骨架：项目卡、空状态与各分区布局。"""

from __future__ import annotations

import os

import customtkinter as ctk

from ..banner import Banner
from ..icons import icon
from ..theme import (
    ACCENT,
    ADD,
    ADD_SOFT,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    CARD_RADIUS,
    DANGER,
    DANGER_SOFT,
    MUTED,
    SELECTED,
    TEXT,
)
from .resources import ResourcesMixin
from .scripts import ScriptsMixin


class DetailMixin(ScriptsMixin, ResourcesMixin):
    """右侧详情：项目卡与脚本 / 连接 / 数据库 / 隧道 / 链接 / 密钥 / 打开方式分区。"""

    def _build_detail(self) -> None:
        self._show_hidden_scripts = False
        # 每个项目脚本卡片的可刷新控件，切眼睛时只更新这些，不重建整页（避免闪烁）
        self._script_views: dict[str, dict] = {}
        # 详情区宿主：详情常驻其中，空状态作为覆盖层，避免滚动区反复显隐
        self._detail_host = ctk.CTkFrame(self, fg_color="transparent")
        self._detail_host.pack(side="left", fill="both", expand=True, padx=(8, 16), pady=12)
        self.detail = ctk.CTkScrollableFrame(
            self._detail_host, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.detail.pack(fill="both", expand=True)
        self._build_empty_state()
        self._show_empty_state()

    def _build_empty_state(self) -> None:
        """未选中项目时的空状态：当前图标 + 标题 + 说明 + 添加入口。"""
        self._empty_view = ctk.CTkFrame(self._detail_host, fg_color=BG)
        wrap = ctk.CTkFrame(self._empty_view, fg_color="transparent")
        wrap.place(relx=0.5, rely=0.47, anchor="center")

        self._banner = Banner(wrap, width=520, height=148)
        self._banner.pack()

        ctk.CTkLabel(
            wrap, text="还没有选择项目", text_color=TEXT,
            font=ctk.CTkFont(size=17, weight="bold"),
        ).pack(pady=(24, 0))
        ctk.CTkButton(
            wrap, text="  添加项目", image=icon("plus", ACCENT, 15),
            compound="left", width=118, height=32, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=ACCENT, hover_color=SELECTED,
            font=ctk.CTkFont(size=12), command=self.open_add_project_dialog,
        ).pack(pady=(22, 0))
        self._empty_view.bind("<Configure>", self._fit_banner)
        self.refresh_empty_logo()

    def _fit_banner(self, event) -> None:
        """横幅宽度跟随右侧区域，限制在 320–560 之间。"""
        if not hasattr(self, "_banner"):
            return
        width = max(320, min(560, event.width - 80))
        if abs(width - self._banner.winfo_width()) > 4:
            self._banner.configure(width=width)

    def _show_empty_state(self) -> None:
        """把空状态覆盖到详情区上（详情区本身保持常驻）。"""
        self._empty_view.place(
            in_=self._detail_host, relx=0, rely=0, relwidth=1, relheight=1
        )
        self._empty_view.lift()

    def refresh_empty_logo(self, name: str | None = None) -> None:
        """空状态横幅里的图标跟随设置里的图标切换。"""
        if not hasattr(self, "_banner"):
            return
        self._banner.set_logo(name)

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
        self.set_hint("")
        if old is not None and old in self._project_buttons:
            self._style_project_button(self._project_buttons[old], False)
        if name in self._project_buttons:
            self._style_project_button(self._project_buttons[name], True)
        self._render_detail()

    def _render_detail(self) -> None:
        if self._detail_current is not None:
            self._detail_current.pack_forget()
            self._detail_current = None
        self._empty_view.place_forget()

        p = self._selected_project()
        if p is None:
            self._show_empty_state()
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

    def _section(
        self, parent, title: str, on_add=None, count: int | str | None = None, extra=None
    ) -> ctk.CTkFrame:
        """卡片式分区：标题 + 数量 + 右侧附加按钮 / 可选加号，返回内容容器。"""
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
        if extra is not None:
            extra(head)
        if on_add is not None:
            ctk.CTkButton(
                head, width=26, height=24, text="", image=icon("plus", MUTED, 14),
                fg_color="transparent", border_width=1, border_color=BORDER,
                corner_radius=7, hover_color=CARD_HOVER, command=on_add,
            ).pack(side="right")
        body = ctk.CTkFrame(card, fg_color="transparent")
        body.pack(fill="x", padx=16, pady=(0, 14))
        return body

    @staticmethod
    def _empty(body, text: str) -> None:
        ctk.CTkLabel(
            body, text=text, text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        ).pack(fill="x", pady=(2, 4))

    def _build_detail_content(self, frame: ctk.CTkFrame, p: dict) -> None:
        # ---- 顶部项目卡 ----
        card = self._card(frame)
        inner = ctk.CTkFrame(card, fg_color="transparent")
        inner.pack(fill="x", padx=18, pady=16)

        title = ctk.CTkFrame(inner, fg_color="transparent")
        title.pack(fill="x")

        heading = ctk.CTkFrame(title, fg_color="transparent")
        heading.pack(side="left")
        ctk.CTkLabel(
            heading, text=p["name"], font=ctk.CTkFont(size=22, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        if p["group"]:
            ctk.CTkLabel(
                heading, text=f"  {p['group']}  ", fg_color=SELECTED, corner_radius=6,
                text_color=ACCENT, font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(10, 0), pady=(4, 0))
        if not os.path.isdir(p["path"]):
            ctk.CTkLabel(
                heading, text="  目录不存在", text_color=DANGER,
                font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(8, 0), pady=(4, 0))

        # 卡片右上角：四个方形图标按钮；悬停时在底部状态栏说明用途
        actions = ctk.CTkFrame(title, fg_color="transparent")
        actions.pack(side="right")

        def icon_action(
            image_name: str, hint: str, command,
            danger: bool = False, primary: bool = False,
        ):
            color = ADD if primary else (DANGER if danger else MUTED)
            hover = (
                ADD_SOFT if primary else (DANGER_SOFT if danger else CARD_HOVER)
            )
            btn = ctk.CTkButton(
                actions, text="", image=icon(image_name, color, 14),
                width=30, height=30, corner_radius=8, fg_color="transparent",
                border_width=1, border_color=BORDER,
                hover_color=hover, command=command,
            )
            btn.bind("<Enter>", lambda _e: self.set_hint(hint))
            btn.bind("<Leave>", lambda _e: self.set_hint(""))
            return btn

        icon_action(
            "x", "移出项目 · 从 csman 移除，不会删除磁盘上的文件",
            self.remove_project_action, danger=True,
        ).pack(side="right")
        icon_action(
            "pencil", "修改信息 · 修改项目名称、分组、简介和路径",
            self.open_edit_project_dialog,
        ).pack(side="right", padx=(0, 8))
        icon_action(
            "folder-open", "打开目录 · 在文件资源管理器中打开项目",
            self.open_folder,
        ).pack(side="right", padx=(0, 8))
        icon_action(
            "code", "编辑器打开 · 用默认编辑器打开项目",
            self.open_editor,
        ).pack(side="right", padx=(0, 8))

        def add_menu(btn: ctk.CTkButton) -> None:
            self._popup_menu(
                btn.winfo_rootx(),
                btn.winfo_rooty() + btn.winfo_height() + 6,
                [
                    ("连接", self.open_add_conn_dialog),
                    ("数据库", self.open_add_db_dialog),
                    ("链接", self.open_add_site_dialog),
                    ("密钥", self.open_add_secret_dialog),
                    ("打开方式", self.open_add_open_dialog),
                    ("隧道", self.open_add_tunnel_dialog),
                ],
            )

        add_btn = icon_action(
            "plus", "添加 · 连接 / 数据库 / 链接 / 密钥 / 打开方式 / 隧道",
            lambda: None, primary=True,
        )
        add_btn.configure(command=lambda: add_menu(add_btn))
        add_btn.pack(side="right", padx=(0, 8))

        # 简介与路径同一行：简介靠左、路径靠右；没有简介时路径仍靠左
        meta = ctk.CTkFrame(inner, fg_color="transparent")
        meta.pack(fill="x", pady=(8, 0))

        path_box = ctk.CTkFrame(meta, fg_color="transparent")
        ctk.CTkLabel(
            path_box, text="", image=icon("folder", MUTED, 12)
        ).pack(side="left", padx=(0, 5))
        ctk.CTkLabel(
            path_box, text=p["path"], text_color=MUTED,
            font=ctk.CTkFont(size=11), anchor="w",
        ).pack(side="left")

        if p["description"]:
            path_box.pack(side="right", padx=(20, 0))
            desc_label = ctk.CTkLabel(
                meta, text=p["description"], text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w", justify="left",
            )
            desc_label.pack(side="left", fill="x", expand=True)
            meta.bind(
                "<Configure>",
                lambda e, lb=desc_label, pb=path_box: lb.configure(
                    wraplength=max(160, e.width - pb.winfo_width() - 20)
                ),
                add="+",
            )
        else:
            path_box.pack(side="left")

        # ---- 脚本 ----
        all_scripts = p["scripts"]
        hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
        scripts = [
            s for s in all_scripts
            if self._show_hidden_scripts or not s.get("hidden")
        ]
        count_text = (
            f"{len(scripts)}/{len(all_scripts)}" if hidden_count else len(scripts)
        )

        def eye(head):
            # 始终显示：没有隐藏脚本时也保留按钮，方便知道这个开关在哪。
            # 同一只眼睛，蓝色=正在显示隐藏项，灰色=隐藏项未显示。
            count = ctk.CTkLabel(
                head, text=str(count_text),
                font=ctk.CTkFont(size=11), text_color=MUTED,
            )
            count.pack(side="left", padx=(6, 0))
            # 尺寸和边框与分区右上角的加号按钮保持一致
            btn = ctk.CTkButton(
                head, width=26, height=24, text="",
                fg_color="transparent", border_width=1, border_color=BORDER,
                hover_color=CARD_HOVER, corner_radius=7,
                command=self._toggle_hidden_scripts,
            )
            btn.pack(side="right")
            self._script_views[p["name"]] = {
                "body": None, "count": count, "eye": btn, "all": all_scripts,
            }
            self._apply_eye(btn)

        body = self._section(frame, "脚本", extra=eye)
        self._script_views[p["name"]]["body"] = body
        if scripts:
            # 先让项目卡和其余分区立刻显示，脚本网格等这一帧画完再填
            ctk.CTkLabel(
                body, text="加载脚本…", text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=2)
            frame.after(16, lambda b=body, a=all_scripts: self._render_script_body(b, a))
        elif all_scripts:
            self._empty(
                body,
                f"{hidden_count} 个脚本已隐藏 · 点右上角眼睛按钮显示",
            )
        else:
            self._empty(body, "在 justfile 里添加 recipe 后会自动出现")

        # ---- 连接 ----
        # 空分区整块隐藏，避免一堆“还没有…”占位；添加统一走右上角「＋」
        conns = p["connections"]
        if conns:
            body = self._section(frame, "连接", self.open_add_conn_dialog, len(conns))
            for c in conns:
                self._render_conn_row(body, c)

        # ---- 数据库 ----
        dbs = p["databases"]
        if dbs:
            body = self._section(frame, "数据库", self.open_add_db_dialog, len(dbs))
            for d in dbs:
                self._render_db_row(body, d)

        # ---- 隧道 ----
        tunnels = p["tunnels"]
        if tunnels:
            body = self._section(frame, "隧道", self.open_add_tunnel_dialog, len(tunnels))
            for t in tunnels:
                self._render_tunnel_row(body, t)

        # ---- 链接 ----
        sites = p["sites"]
        if sites:
            body = self._section(frame, "链接", self.open_add_site_dialog, len(sites))
            for s in sites:
                self._render_site_row(body, s)

        # ---- 密钥 ----
        secrets_list = p["secrets"]
        if secrets_list:
            body = self._section(
                frame, "密钥", self.open_add_secret_dialog, len(secrets_list)
            )
            for key, s in secrets_list.items():
                self._render_secret_row(body, key, s)

        # ---- 打开方式 ----
        opens = p["opens"]
        if opens:
            body = self._section(frame, "打开方式", self.open_add_open_dialog, len(opens))
            ctk.CTkLabel(
                body, text="勾选一项作为项目默认打开方式", text_color=MUTED,
                font=ctk.CTkFont(size=11), anchor="w",
            ).pack(fill="x", pady=(0, 2))
            default_var = ctk.StringVar(value=p.get("default_open", ""))
            for t in opens:
                self._render_open_row(body, t, default_var)
