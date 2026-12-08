"""详情面板骨架：项目卡、空状态与各分区布局。"""

from __future__ import annotations

import os

import customtkinter as ctk

from ...backend import load_config_json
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
        # 详情区宿主：详情常驻其中，空状态作为覆盖层，避免滚动区反复显隐
        self._detail_host = ctk.CTkFrame(self, fg_color="transparent")
        self._detail_host.pack(side="left", fill="both", expand=True, padx=(8, 16), pady=12)
        self.detail = ctk.CTkScrollableFrame(
            self._detail_host, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.detail.pack(fill="both", expand=True)
        # 顶部项目卡和各分区卡片都只建一次，切换项目只换文字与内容
        self._build_detail_header()
        self._build_detail_sections()
        self._build_empty_state()
        self._show_empty_state()

    def _build_detail_header(self) -> None:
        """顶部项目卡只建一次。

        切换项目时只更新文字和显隐；按钮命令在点击时才读取当前选中项目，
        所以不需要重新绑定，也就不会整块重建。
        """
        card = self._card(self.detail)
        inner = ctk.CTkFrame(card, fg_color="transparent")
        inner.pack(fill="x", padx=18, pady=16)

        title = ctk.CTkFrame(inner, fg_color="transparent")
        title.pack(fill="x")

        heading = ctk.CTkFrame(title, fg_color="transparent")
        heading.pack(side="left")
        self._hdr_name = ctk.CTkLabel(
            heading, text="", font=ctk.CTkFont(size=22, weight="bold"),
            text_color=TEXT, anchor="w",
        )
        self._hdr_name.pack(side="left")
        self._hdr_group = ctk.CTkLabel(
            heading, text="", fg_color=SELECTED, corner_radius=6,
            text_color=ACCENT, font=ctk.CTkFont(size=11, weight="bold"),
        )
        self._hdr_missing = ctk.CTkLabel(
            heading, text="  目录不存在", text_color=DANGER,
            font=ctk.CTkFont(size=11, weight="bold"),
        )

        # 卡片右上角：五个方形图标按钮；悬停时在底部状态栏说明用途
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
                    ("连接", self.open_add_conn_dialog, "terminal"),
                    ("数据库", self.open_add_db_dialog, "database"),
                    ("链接", self.open_add_site_dialog, "link"),
                    ("密钥", self.open_add_secret_dialog, "key"),
                    ("打开方式", self.open_add_open_dialog, "folder-open"),
                    ("隧道", self.open_add_tunnel_dialog, "route"),
                    ("从 YAML 导入", self.open_import_yaml_dialog, "file-text"),
                ],
            )

        add_btn = icon_action(
            "plus", "添加 · 连接 / 数据库 / 链接 / 密钥 / 打开方式 / 隧道",
            lambda: None, primary=True,
        )
        add_btn.configure(command=lambda: add_menu(add_btn))
        add_btn.pack(side="right", padx=(0, 8))

        # 简介与路径同一行：简介靠左、路径靠右；没有简介时路径仍靠左
        self._hdr_meta = ctk.CTkFrame(inner, fg_color="transparent")
        self._hdr_meta.pack(fill="x", pady=(8, 0))

        self._hdr_path_box = ctk.CTkFrame(self._hdr_meta, fg_color="transparent")
        ctk.CTkLabel(
            self._hdr_path_box, text="", image=icon("folder", MUTED, 12)
        ).pack(side="left", padx=(0, 5))
        self._hdr_path = ctk.CTkLabel(
            self._hdr_path_box, text="", text_color=MUTED,
            font=ctk.CTkFont(size=11), anchor="w",
        )
        self._hdr_path.pack(side="left")

        self._hdr_desc = ctk.CTkLabel(
            self._hdr_meta, text="", text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w", justify="left",
        )
        self._hdr_meta.bind("<Configure>", self._fit_header_desc, add="+")

    def _fit_header_desc(self, event) -> None:
        if not self._hdr_desc.cget("text"):
            return
        width = max(160, event.width - self._hdr_path_box.winfo_width() - 20)
        self._hdr_desc.configure(wraplength=width)

    def _update_detail_header(self, p: dict) -> None:
        self._hdr_name.configure(text=p["name"])
        self._hdr_group.pack_forget()
        self._hdr_missing.pack_forget()
        if p["group"]:
            self._hdr_group.configure(text=f"  {p['group']}  ")
            self._hdr_group.pack(side="left", padx=(10, 0), pady=(4, 0))
        if not os.path.isdir(p["path"]):
            self._hdr_missing.pack(side="left", padx=(8, 0), pady=(4, 0))

        self._hdr_path.configure(text=p["path"])
        self._hdr_desc.pack_forget()
        self._hdr_path_box.pack_forget()
        if p["description"]:
            # 先放右侧路径，再放左侧简介，简介才能占满剩余宽度
            self._hdr_path_box.pack(side="right", padx=(20, 0))
            self._hdr_desc.configure(text=p["description"])
            self._hdr_desc.pack(side="left", fill="x", expand=True)
        else:
            self._hdr_path_box.pack(side="left")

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
        # 目标在收起的分组里时先展开，否则列表重建后这一行不存在
        p = next((x for x in self.projects if x["name"] == name), None)
        if p is not None and self._expand_group(p["group"]):
            self._render_project_list()
        if old is not None and old in self._project_buttons:
            self._style_project_button(self._project_buttons[old], False)
        if name in self._project_buttons:
            self._style_project_button(self._project_buttons[name], True)
        self._render_detail()

    def _render_detail(self) -> None:
        p = self._selected_project()
        if p is None:
            self._show_empty_state()
            return

        self._empty_view.place_forget()
        try:
            self._row_cfg = load_config_json()
        except Exception:
            self._row_cfg = {}
        self._update_detail_header(p)
        self._render_sections(p)
        try:
            self.detail._parent_canvas.yview_moveto(0)
        except Exception:
            pass

    def _card(self, parent) -> ctk.CTkFrame:
        card = ctk.CTkFrame(parent, fg_color=CARD, corner_radius=CARD_RADIUS)
        card.pack(fill="x", pady=(0, 10))
        return card

    def _section_card(self, title: str, on_add=None, icon_name: str = "") -> dict:
        """分区卡片只建一次，之后只换 body 里的内容。

        返回的 add 按钮命令在点击时才读取当前选中项目，不需要按项目重绑。
        """
        card = self._card(self.detail)
        head = ctk.CTkFrame(card, fg_color="transparent")
        head.pack(fill="x", padx=16, pady=(12, 8))
        if icon_name:
            ctk.CTkLabel(
                head, text="", image=icon(icon_name, MUTED, 14)
            ).pack(side="left", padx=(0, 7))
        ctk.CTkLabel(
            head, text=title, font=ctk.CTkFont(size=14, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        count = ctk.CTkLabel(
            head, text="", font=ctk.CTkFont(size=11), text_color=MUTED
        )
        count.pack(side="left", padx=(6, 0))
        add_btn = None
        if on_add is not None:
            add_btn = ctk.CTkButton(
                head, width=26, height=24, text="", image=icon("plus", MUTED, 14),
                fg_color="transparent", border_width=1, border_color=BORDER,
                corner_radius=7, hover_color=CARD_HOVER, command=on_add,
            )
            add_btn.pack(side="right")
        body = ctk.CTkFrame(card, fg_color="transparent")
        body.pack(fill="x", padx=16, pady=(0, 14))
        return {
            "card": card, "head": head, "count": count,
            "add": add_btn, "body": body,
        }

    def _build_detail_sections(self) -> None:
        self._sec_order = [
            "scripts", "connections", "databases",
            "tunnels", "sites", "secrets", "opens",
        ]
        script_sec = self._section_card("脚本", icon_name="terminal")
        # 眼睛按钮：蓝色=正在显示隐藏项，灰色=隐藏项未显示
        self._eye_btn = ctk.CTkButton(
            script_sec["head"], width=26, height=24, text="",
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, corner_radius=7,
            command=self._toggle_hidden_scripts,
        )
        self._eye_btn.pack(side="right")
        self._apply_eye(self._eye_btn)
        self._script_body = script_sec["body"]
        self._script_count = script_sec["count"]
        self._sec = {
            "scripts": script_sec,
            "connections": self._section_card(
                "连接", self.open_add_conn_dialog, icon_name="server"
            ),
            "databases": self._section_card(
                "数据库", self.open_add_db_dialog, icon_name="database"
            ),
            "tunnels": self._section_card(
                "隧道", self.open_add_tunnel_dialog, icon_name="route"
            ),
            "sites": self._section_card(
                "链接", self.open_add_site_dialog, icon_name="link"
            ),
            "secrets": self._section_card(
                "密钥", self.open_add_secret_dialog, icon_name="key"
            ),
            "opens": self._section_card(
                "打开方式", self.open_add_open_dialog, icon_name="monitor"
            ),
        }

    @staticmethod
    def _empty(body, text: str) -> None:
        ctk.CTkLabel(
            body, text=text, text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        ).pack(fill="x", pady=(2, 4))

    def _render_sections(self, p: dict) -> None:
        visible = {key: False for key in self._sec_order}
        visible["scripts"] = True

        # ---- 脚本 ----
        all_scripts = p["scripts"]
        hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
        shown = len(self._visible_scripts(all_scripts))
        self._script_count.configure(
            text=str(f"{shown}/{len(all_scripts)}" if hidden_count else shown)
        )
        self._apply_eye(self._eye_btn)
        self._clear(self._script_body)
        if all_scripts:
            ctk.CTkLabel(
                self._script_body, text="加载脚本…", text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=2)
            # 等这一帧画完再填网格；切换项目后旧回调会因项目名不符而跳过
            self.after(16, lambda name=p["name"], ss=all_scripts: self._render_scripts(name, ss))
        else:
            self._empty(self._script_body, "在 justfile 里添加 recipe 后会自动出现")

        # ---- 资源分区：有内容才显示 ----
        for key, items, renderer in (
            ("connections", p["connections"], self._render_conn_row),
            ("databases", p["databases"], self._render_db_row),
            ("tunnels", p["tunnels"], self._render_tunnel_row),
            ("sites", p["sites"], self._render_site_row),
        ):
            body = self._sec[key]["body"]
            self._clear(body)
            if items:
                visible[key] = True
                self._sec[key]["count"].configure(text=str(len(items)))
                if key in ("connections", "sites"):
                    # 名字列按最长名字定宽，右侧信息从同一列开始
                    font = ctk.CTkFont(size=13)
                    name_w = max(font.measure(item["name"]) for item in items) + 14
                    for item in items:
                        renderer(body, item, name_w)
                else:
                    for item in items:
                        renderer(body, item)

        # ---- 密钥（字典） ----
        secrets_list = p["secrets"]
        body = self._sec["secrets"]["body"]
        self._clear(body)
        if secrets_list:
            visible["secrets"] = True
            self._sec["secrets"]["count"].configure(text=str(len(secrets_list)))
            for key, s in secrets_list.items():
                self._render_secret_row(body, key, s)

        # ---- 打开方式 ----
        opens = p["opens"]
        body = self._sec["opens"]["body"]
        self._clear(body)
        if opens:
            visible["opens"] = True
            self._sec["opens"]["count"].configure(text=str(len(opens)))
            default_var = ctk.StringVar(value=p.get("default_open", ""))
            font = ctk.CTkFont(size=13)
            name_w = max(font.measure(t["name"]) for t in opens) + 14
            for t in opens:
                self._render_open_row(body, t, default_var, name_w)

        # 按固定顺序重排，避免隐藏后再显示跑到最后
        for key in self._sec_order:
            self._sec[key]["card"].pack_forget()
        for key in self._sec_order:
            if visible[key]:
                self._sec[key]["card"].pack(fill="x", pady=(0, 10))
