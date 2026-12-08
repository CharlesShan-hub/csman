"""设置 · 命令行页：终端选择与 PATH 设置。"""

from __future__ import annotations

import os
import shutil
from pathlib import Path
from tkinter import filedialog

import customtkinter as ctk

from .... import runner, winenv
from ...dialog_base import _ghost_button
from ...message import show_error, show_info
from ...theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    ON_ACCENT,
    SELECTED,
    TEXT,
)


class CommandPageMixin:
    def _build_command_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="终端", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        self._terminal_count = ctk.CTkLabel(
            head, text="", text_color=MUTED, font=ctk.CTkFont(size=11),
        )
        self._terminal_count.pack(side="left", padx=(6, 0))
        ctk.CTkLabel(
            page, text="勾选即默认；运行脚本 / SSH / 隧道都用它。找不到时点铅笔指定 exe",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        self._terminal_map = dict(runner.TERMINALS)
        self._terminal_list = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self._terminal_list.pack(
            fill="both", expand=True, padx=4, pady=(6, 0)
        )
        self._render_terminals()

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

    # ---------- 终端行 ----------

    def _terminal_paths(self) -> dict:
        paths = self.config.get("terminal_paths")
        return paths if isinstance(paths, dict) else {}

    def _ensure_terminal_paths(self) -> dict:
        paths = self.config.get("terminal_paths")
        if not isinstance(paths, dict):
            paths = {}
            self.config["terminal_paths"] = paths
        return paths

    def _current_terminal_key(self) -> str:
        current = str(self.config.get("terminal") or next(iter(self._terminal_map)))
        if current in self._terminal_map:
            return current
        kind = runner._terminal_kind(current)
        return kind if kind in self._terminal_map else next(iter(self._terminal_map))

    def _terminal_path(self, key: str) -> str:
        """优先用配置的自定义路径，其次自动探测。"""
        custom = str(self._terminal_paths().get(key) or "")
        if custom:
            return custom
        current = str(self.config.get("terminal") or "")
        if current not in self._terminal_map and runner._terminal_kind(current) == key:
            return current
        return shutil.which(key) or ""

    def _render_terminals(self) -> None:
        for w in self._terminal_list.winfo_children():
            w.destroy()
        default_key = self._current_terminal_key()
        found = sum(1 for key in self._terminal_map if self._terminal_path(key))
        self._terminal_count.configure(text=f"检测到 {found}/{len(self._terminal_map)}")
        self._terminal_var = ctk.StringVar(value=default_key)
        paths = self._terminal_paths()

        for key, label in self._terminal_map.items():
            path = self._terminal_path(key)
            custom = str(paths.get(key) or "")
            row = ctk.CTkFrame(
                self._terminal_list, fg_color=CARD, corner_radius=10,
                border_width=1, border_color=BORDER,
            )
            row.pack(fill="x", pady=2)
            body = ctk.CTkFrame(row, fg_color="transparent")
            body.pack(fill="x", padx=12, pady=6)

            # 勾选 = 默认终端（共享变量，天然互斥）
            ctk.CTkCheckBox(
                body, width=22, text="", variable=self._terminal_var,
                onvalue=key, offvalue="",
                checkbox_width=18, checkbox_height=18,
                border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
                checkmark_color=ON_ACCENT,
                command=lambda prev=default_key: self._on_terminal_default(prev),
            ).pack(side="left", padx=(0, 10))

            tools = ctk.CTkFrame(body, fg_color="transparent")
            tools.pack(side="right")
            _ghost_button(
                tools, "pencil",
                lambda k=key, p=path: self._pick_terminal_path(k, p),
            ).pack(side="right")
            if custom:
                _ghost_button(
                    tools, "x", lambda k=key: self._clear_terminal_path(k)
                ).pack(side="right", padx=(0, 2))
            if key == default_key:
                ctk.CTkLabel(
                    tools, text=" 默认 ", fg_color=SELECTED, text_color=ACCENT,
                    corner_radius=6, font=ctk.CTkFont(size=11, weight="bold"),
                ).pack(side="right", padx=(0, 6))

            text = ctk.CTkFrame(body, fg_color="transparent")
            text.pack(side="left", fill="x", expand=True)
            ctk.CTkLabel(
                text, text=label, text_color=TEXT,
                font=ctk.CTkFont(size=13, weight="bold"), anchor="w",
            ).pack(fill="x")
            if path:
                shown = path + ("  (自定义)" if custom else "")
                if custom and not Path(path).is_file():
                    shown += "  (文件不存在)"
            else:
                shown = "未检测到，点铅笔指定路径"
            ctk.CTkLabel(
                text, text=shown, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=(1, 0))

    def _on_terminal_default(self, previous: str) -> None:
        key = self._terminal_var.get()
        if not key:
            # 默认终端必须有一个：取消勾选无效，弹回原来的
            self._terminal_var.set(previous)
            return
        self.config["terminal"] = key
        if self.run_action is not None:
            self.run_action(
                "config", "terminal", key,
                ok_msg=f"默认终端：{self._terminal_map[key]}",
            )
        self.after(10, self._render_terminals)

    def _pick_terminal_path(self, key: str, current: str) -> None:
        label = self._terminal_map[key]
        parent = str(Path(current).parent) if current else ""
        path = filedialog.askopenfilename(
            title=f"选择 {label} 的可执行文件",
            initialdir=parent if parent and Path(parent).is_dir() else None,
            filetypes=[("可执行文件", "*.exe"), ("所有文件", "*.*")],
        )
        if not path:
            return
        if runner.IS_WINDOWS and runner._terminal_kind(path) != key:
            show_error(
                self, f"这不是 {label} 的可执行文件，按文件名需要 {key}.exe"
            )
            return
        self._ensure_terminal_paths()[key] = path
        if self.run_action is not None:
            self.run_action(
                "config", "terminal-path", key, path,
                ok_msg=f"{label} 路径已保存",
            )
        self.after(10, self._render_terminals)

    def _clear_terminal_path(self, key: str) -> None:
        self._ensure_terminal_paths().pop(key, None)
        if self.run_action is not None:
            self.run_action(
                "config", "terminal-path", key, "--clear",
                ok_msg=f"{self._terminal_map[key]} 已恢复自动探测",
            )
        self.after(10, self._render_terminals)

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
