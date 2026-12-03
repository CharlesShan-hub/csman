"""全局设置弹窗：左侧分类导航 + 右侧内容。"""

from __future__ import annotations

import os
import webbrowser
from pathlib import Path
from tkinter import filedialog

import customtkinter as ctk
from PIL import Image

from .. import __version__, backup as backup_mod
from .. import runner, winenv
from ..assets import DEFAULT_LOGO, asset_file, list_logos, logo_dir, resolve_logo
from ..backend import csman_exe, load_connections_json, load_editors_json
from ..themes import APPEARANCES, THEMES, resolve_theme
from .dialog_base import _ghost_button, _make_modal
from .dialog_forms import (
    BackupExportDialog,
    BackupRestoreDialog,
    ConnectionDialog,
    EditorDialog,
)
from .message import ask_yes_no, show_error, show_info
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    GITHUB_URL,
    ICON_URL,
    MUTED,
    SELECTED,
    SIDEBAR,
    TEXT,
)


# ---------- 设置弹窗 ----------


class SettingsDialog(ctk.CTkToplevel):
    """全局设置弹窗：左侧分类导航 + 右侧内容（连接 / 编辑器 / 界面 / 图标 / 命令行 / 备份 / 介绍）。"""

    def __init__(
        self,
        master,
        connections_list: list[dict] | None = None,
        editors_list: list[dict] | None = None,
        run_action=None,
        config: dict | None = None,
        logo: str | None = None,
        on_logo_change=None,
        on_theme_change=None,
        start_page: str = "连接",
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
        self.on_theme_change = on_theme_change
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
        for name in ("连接", "编辑器", "界面", "图标", "命令行", "备份与恢复", "介绍"):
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

    def _build_appearance_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="界面", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="深色 / 浅色 / 跟随系统，切换后自动重启窗口生效",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        ctk.CTkLabel(
            page, text="外观模式", text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(fill="x", padx=4, pady=(12, 4))
        self._mode_labels = {label: key for key, label in APPEARANCES.items()}
        self._mode_switch = ctk.CTkSegmentedButton(
            page, values=list(APPEARANCES.values()), command=self._change_appearance,
            fg_color=CARD, selected_color=ACCENT, selected_hover_color=ACCENT_HOVER,
            unselected_color=CARD, unselected_hover_color=CARD_HOVER,
            text_color=TEXT, font=ctk.CTkFont(size=12),
        )
        self._mode_switch.set(APPEARANCES[self.appearance])
        self._mode_switch.pack(fill="x", padx=4, pady=(0, 12))

        grid = ctk.CTkFrame(page, fg_color="transparent")
        grid.pack(fill="both", expand=True, padx=4)
        self._theme_cards: dict[str, ctk.CTkFrame] = {}
        for mode, title in (("dark", "深色主题"), ("light", "浅色主题")):
            ctk.CTkLabel(
                grid, text=title, text_color=MUTED, anchor="w",
                font=ctk.CTkFont(size=12, weight="bold"),
            ).pack(fill="x", padx=2, pady=(4, 6))
            row = ctk.CTkFrame(grid, fg_color="transparent")
            row.pack(fill="x")
            for col in range(2):
                row.grid_columnconfigure(col, weight=1)
            items = [(n, p) for n, p in THEMES.items() if p["mode"] == mode]
            for col, (name, palette) in enumerate(items):
                card = self._theme_card(row, name, palette)
                card.grid(
                    row=0, column=col, sticky="ew",
                    padx=(0, 6) if col == 0 else (6, 0),
                )
                self._theme_cards[name] = card
            ctk.CTkFrame(grid, height=6, fg_color="transparent").pack(fill="x")

    def _theme_card(self, parent, name: str, palette: dict) -> ctk.CTkFrame:
        card = ctk.CTkFrame(
            parent, fg_color=CARD, corner_radius=10, border_width=2,
            border_color=ACCENT if name == self.theme else BORDER,
        )
        preview = ctk.CTkFrame(card, fg_color=palette["bg"], corner_radius=8, height=46)
        preview.pack(fill="x", padx=10, pady=(10, 6))
        preview.pack_propagate(False)
        ctk.CTkFrame(
            preview, fg_color=palette["sidebar"], width=40, corner_radius=5,
        ).pack(side="left", fill="y", padx=(6, 4), pady=6)
        panel = ctk.CTkFrame(preview, fg_color=palette["card"], corner_radius=5)
        panel.pack(side="left", fill="both", expand=True, padx=(0, 6), pady=6)
        ctk.CTkLabel(
            panel, text="Aa", text_color=palette["text"],
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(side="left", padx=8)
        ctk.CTkFrame(
            panel, fg_color=palette["accent"], width=22, height=8, corner_radius=4,
        ).pack(side="right", padx=8)

        foot = ctk.CTkFrame(card, fg_color="transparent")
        foot.pack(fill="x", padx=10, pady=(0, 10))
        ctk.CTkLabel(
            foot, text=name, text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(side="left")
        if name == self.theme:
            ctk.CTkLabel(
                foot, text="当前", text_color=ACCENT, font=ctk.CTkFont(size=11),
            ).pack(side="right")

        def bind(widget) -> None:
            widget.bind("<Button-1>", lambda _e, n=name: self._pick_theme(n))
            widget.configure(cursor="hand2")
            for child in widget.winfo_children():
                bind(child)

        bind(card)
        return card

    def _change_appearance(self, label: str) -> None:
        key = self._mode_labels.get(label)
        if key is None or key == self.appearance:
            return
        self.appearance = key
        self._save_appearance(key, None)

    def _pick_theme(self, name: str) -> None:
        palette = THEMES.get(name)
        if palette is None:
            return
        mode = palette["mode"]
        if name == self.theme and mode == self.appearance:
            return
        self.theme, self.appearance = name, mode
        self._save_appearance(mode, name)

    def _save_appearance(self, mode: str, theme: str | None) -> None:
        if self.run_action is None or self._applying_theme:
            return
        self._applying_theme = True
        args = ["config", "appearance", mode]
        if theme:
            args.append(theme)

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                self._applying_theme = False
                return
            if self.on_theme_change is not None:
                self.on_theme_change()

        self.run_action(*args, ok_msg="外观已保存，正在重启…", on_done=done)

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
        self._terminal_map = dict(runner.TERMINALS)
        current = str(self.config.get("terminal", next(iter(self._terminal_map))))
        current_label = next(
            (k for k, v in self._terminal_map.items() if v == current),
            next(iter(self._terminal_map)),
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
            page, text=self._path_hint(), text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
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

    def _build_about_page(self, page: ctk.CTkFrame) -> None:
        wrap = ctk.CTkFrame(page, fg_color="transparent")
        wrap.pack(fill="both", expand=True, padx=4)

        path = resolve_logo(self.logo)
        if path is not None:
            try:
                self._about_logo = ctk.CTkImage(Image.open(path), size=(76, 76))
                ctk.CTkLabel(wrap, text="", image=self._about_logo).pack(pady=(18, 8))
            except Exception:
                pass

        ctk.CTkLabel(
            wrap, text="csman", font=ctk.CTkFont(size=26, weight="bold"),
            text_color=TEXT,
        ).pack()
        ctk.CTkLabel(
            wrap, text=f"v{__version__} · 项目资源管理器",
            font=ctk.CTkFont(size=12), text_color=MUTED,
        ).pack(pady=(2, 16))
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
                wrap, text="GitHub 仓库 ↗", width=150, height=34, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=TEXT, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12, weight="bold"),
                command=lambda: webbrowser.open(GITHUB_URL),
            )
        github_btn.pack()
        ctk.CTkButton(
            wrap, text="图标素材来自 iconfont「猫猫合集」↗",
            height=22, fg_color="transparent", hover_color=CARD_HOVER,
            text_color=MUTED, font=ctk.CTkFont(size=11),
            command=lambda: webbrowser.open(ICON_URL),
        ).pack(pady=(8, 0))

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
        value = self._terminal_map.get(label, next(iter(self._terminal_map)))
        self.config["terminal"] = value
        if self.run_action is not None:
            self.run_action("config", "terminal", value, ok_msg=f"新终端已切换为 {label}")

    def _path_hint(self) -> str:
        if os.name == "nt":
            return "把 exe 所在目录加入用户 PATH，之后任意终端都能敲 csman"
        return "确保 csman 在 PATH 中；推荐 pipx 安装，或软链到 ~/.local/bin"

    def _render_path_state(self) -> None:
        if not self._exe_dir:
            self._path_label.configure(text="找不到 csman 可执行文件，PATH 设置不可用")
            self._path_status.configure(text="")
            self._path_button.configure(state="disabled")
            return
        self._path_label.configure(text=f"csman：{self._exe}")
        if os.name != "nt":
            self._path_status.configure(
                text="非 Windows 平台不自动改系统 PATH，请用 pipx 安装或手动软链"
            )
            self._path_button.configure(text="无需设置", state="disabled")
            return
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
