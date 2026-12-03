"""设置 · 命令行页：终端选择与 PATH 设置。"""

from __future__ import annotations

import os
from pathlib import Path

import customtkinter as ctk

from .... import runner, winenv
from ...message import show_error, show_info
from ...theme import BORDER, CARD, CARD_HOVER, MUTED, TEXT


class CommandPageMixin:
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
