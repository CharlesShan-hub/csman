"""设置弹窗外壳：左侧分类导航 + 右侧内容。"""

from __future__ import annotations

from pathlib import Path

import customtkinter as ctk

from ... import __version__
from ...assets import DEFAULT_LOGO
from ...backend import csman_exe
from ...themes import resolve_theme
from ..dialog_base import _make_modal
from ..theme import BG, BORDER, CARD_HOVER, MUTED, SELECTED, SIDEBAR, TEXT
from .pages.about import AboutPageMixin
from .pages.appearance import AppearancePageMixin
from .pages.backup import BackupPageMixin
from .pages.command import CommandPageMixin
from .pages.connections import ConnectionsPageMixin
from .pages.editors import EditorsPageMixin
from .pages.groups import GroupsPageMixin
from .pages.logo import LogoPageMixin
from .pages.row_actions import RowActionsPageMixin


class SettingsDialog(
    ConnectionsPageMixin,
    EditorsPageMixin,
    RowActionsPageMixin,
    GroupsPageMixin,
    AppearancePageMixin,
    LogoPageMixin,
    CommandPageMixin,
    BackupPageMixin,
    AboutPageMixin,
    ctk.CTkToplevel,
):
    """全局设置弹窗：左侧分类导航 + 右侧内容（连接 / 编辑器 / 行内操作 / 分组 / 界面 / 图标 / 命令行 / 备份 / 介绍）。"""

    def __init__(
        self,
        master,
        connections_list: list[dict] | None = None,
        editors_list: list[dict] | None = None,
        groups_list: list[str] | None = None,
        run_action=None,
        config: dict | None = None,
        logo: str | None = None,
        on_logo_change=None,
        on_theme_change=None,
        on_row_actions_change=None,
        on_groups_change=None,
        start_page: str = "连接",
    ):
        super().__init__(master)
        self.title("csman 设置")
        self.geometry("780x660")
        self.resizable(False, True)
        self.configure(fg_color=BG)
        self.run_action = run_action
        self.connections = list(connections_list or [])
        self.editors = list(editors_list or [])
        self.groups_list = list(groups_list or [])
        self.config = dict(config or {})
        self.logo = logo or DEFAULT_LOGO
        self.on_logo_change = on_logo_change
        self.on_theme_change = on_theme_change
        self.on_row_actions_change = on_row_actions_change
        self.on_groups_change = on_groups_change
        self.appearance, self.theme = resolve_theme(self.config)
        self._applying_theme = False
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
        for name in ("连接", "编辑器", "行内操作", "分组", "界面", "图标", "命令行", "备份与恢复", "介绍"):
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
        self._build_row_actions_page(self.pages["行内操作"])
        self._build_groups_page(self.pages["分组"])
        self._build_appearance_page(self.pages["界面"])
        self._build_logo_page(self.pages["图标"])
        self._build_command_page(self.pages["命令行"])
        self._build_backup_page(self.pages["备份与恢复"])
        self._build_about_page(self.pages["介绍"])
        self._show_page(start_page if start_page in self.pages else "连接")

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
