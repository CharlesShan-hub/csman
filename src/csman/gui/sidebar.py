"""主窗口侧栏：搜索框 + 项目列表。"""

from __future__ import annotations

from collections import Counter

import customtkinter as ctk

from .. import __version__
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    SELECTED,
    SIDEBAR,
    SIDEBAR_WIDTH,
    TEXT,
)


class SidebarMixin:
    """左侧栏：搜索、项目列表渲染与选中样式。"""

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
        search_row = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        search_row.pack(fill="x", padx=14, pady=(0, 8))
        ctk.CTkEntry(
            search_row, placeholder_text="🔍 搜索项目...", textvariable=self.search_var,
            height=32, corner_radius=8, fg_color=CARD, border_color=BORDER,
            text_color=TEXT, placeholder_text_color=MUTED,
        ).pack(side="left", fill="x", expand=True)
        ctk.CTkButton(
            search_row, text="＋", width=32, height=32, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=16, weight="bold"),
            command=self.open_add_project_dialog,
        ).pack(side="left", padx=(8, 0))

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
