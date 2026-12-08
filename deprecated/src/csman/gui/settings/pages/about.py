"""设置 · 介绍页：品牌横幅、简介与仓库入口。"""

from __future__ import annotations

import webbrowser

import customtkinter as ctk
from PIL import Image

from ....assets import asset_file
from ...icons import icon
from ...theme import BORDER, CARD_HOVER, GITHUB_URL, ICON_URL, MUTED, TEXT
from ...banner import Banner


class AboutPageMixin:
    def _build_about_page(self, page: ctk.CTkFrame) -> None:
        wrap = ctk.CTkFrame(page, fg_color="transparent")
        wrap.pack(fill="both", expand=True, padx=4)

        self._about_banner = Banner(wrap, height=148)
        self._about_banner.pack(fill="x", pady=(12, 20))
        ctk.CTkLabel(
            wrap,
            text="把启动脚本、SSH、密码、数据库备忘和常用链接收在一处。\n"
                 "连接全局注册、项目按名字引用，命令行与图形界面共用一套数据。",
            font=ctk.CTkFont(size=12), text_color=TEXT, justify="center",
        ).pack()
        ctk.CTkLabel(
            wrap,
            text="密码保存在系统凭据管理器，备份文件 AES-256 加密。",
            font=ctk.CTkFont(size=11), text_color=MUTED,
        ).pack(pady=(6, 20))

        try:
            self._github_logo = ctk.CTkImage(
                Image.open(asset_file("github.png")), size=(20, 20)
            )
            github_btn = ctk.CTkButton(
                wrap, text="  GitHub 仓库", image=self._github_logo, compound="left",
                width=150, height=34, corner_radius=8, fg_color="transparent",
                border_width=1, border_color=BORDER, text_color=TEXT,
                hover_color=CARD_HOVER, font=ctk.CTkFont(size=12, weight="bold"),
                command=lambda: webbrowser.open(GITHUB_URL),
            )
        except Exception:
            github_btn = ctk.CTkButton(
                wrap, text="GitHub 仓库",
                image=icon("arrow-up-right", MUTED, 12), compound="right",
                width=150, height=34, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=TEXT, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12, weight="bold"),
                command=lambda: webbrowser.open(GITHUB_URL),
            )
        github_btn.pack()
        ctk.CTkButton(
            wrap, text="图标素材来自 iconfont「猫猫合集」",
            image=icon("arrow-up-right", MUTED, 11), compound="right",
            height=22, fg_color="transparent", hover_color=CARD_HOVER,
            text_color=MUTED, font=ctk.CTkFont(size=11),
            command=lambda: webbrowser.open(ICON_URL),
        ).pack(pady=(8, 0))
        ctk.CTkButton(
            wrap, text="界面图标来自 Lucide（ISC）",
            image=icon("arrow-up-right", MUTED, 11), compound="right",
            height=22, fg_color="transparent", hover_color=CARD_HOVER,
            text_color=MUTED, font=ctk.CTkFont(size=11),
            command=lambda: webbrowser.open("https://lucide.dev"),
        ).pack(pady=(2, 0))
