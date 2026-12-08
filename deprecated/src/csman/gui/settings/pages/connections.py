"""设置 · 连接页：全局 SSH 连接的增删改查。"""

from __future__ import annotations

import customtkinter as ctk

from ....backend import load_connections_json
from ...dialog_base import _ghost_button
from ...dialog_forms import ConnectionDialog
from ...icons import icon
from ...message import ask_yes_no, show_error
from ...theme import ACCENT, BORDER, CARD, CARD_HOVER, MUTED, SELECTED, TEXT


class ConnectionsPageMixin:
    def _build_connections_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="连接", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        self._conn_count = ctk.CTkLabel(
            head, text="", text_color=MUTED, font=ctk.CTkFont(size=11),
        )
        self._conn_count.pack(side="left", padx=(6, 0))
        ctk.CTkButton(
            head, width=28, height=28, text="", image=icon("plus", MUTED, 15),
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, command=self.add_connection,
        ).pack(side="right")
        ctk.CTkLabel(
            page, text="全局连接：项目只保存连接名，修改会同步到所有引用项目",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        # 不用 textvariable，否则 CustomTkinter 不显示占位文字
        self._conn_query = ctk.StringVar()
        search = ctk.CTkEntry(
            page, height=32, corner_radius=8,
            placeholder_text="搜索连接名 / 地址 / 用户",
            fg_color=CARD, border_color=BORDER, text_color=TEXT,
            placeholder_text_color=MUTED,
        )
        search.pack(fill="x", padx=4, pady=(8, 0))
        search.bind("<KeyRelease>", lambda _e: self._sync_conn_query(search))
        search.bind("<FocusIn>", lambda _e: search.configure(border_color=ACCENT))
        search.bind("<FocusOut>", lambda _e: search.configure(border_color=BORDER))

        self.connection_list_frame = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.connection_list_frame.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_connections()

    def _sync_conn_query(self, entry: ctk.CTkEntry) -> None:
        value = entry.get()
        if value != self._conn_query.get():
            self._conn_query.set(value)
            self._render_connections()

    def _render_connections(self) -> None:
        for w in self.connection_list_frame.winfo_children():
            w.destroy()
        self._conn_count.configure(text=str(len(self.connections)))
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
            text = "没有匹配的连接" if q else "还没有全局连接，点右上角的加号添加"
            ctk.CTkLabel(
                self.connection_list_frame, text=text, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=(4, 0))
            return
        for c in items:
            row = ctk.CTkFrame(
                self.connection_list_frame, fg_color=CARD, corner_radius=10,
                border_width=1, border_color=BORDER,
            )
            row.pack(fill="x", pady=3)
            body = ctk.CTkFrame(row, fg_color="transparent")
            body.pack(fill="x", padx=12, pady=8)

            tools = ctk.CTkFrame(body, fg_color="transparent")
            tools.pack(side="right")
            _ghost_button(
                tools, "x", lambda cc=c: self.remove_connection(cc)
            ).pack(side="right")
            _ghost_button(
                tools, "pencil", lambda cc=c: self.edit_connection(cc)
            ).pack(side="right", padx=(0, 2))
            if c.get("has_password"):
                ctk.CTkLabel(
                    tools, text=" 已存密码 ", fg_color=SELECTED,
                    text_color=ACCENT, corner_radius=6,
                    font=ctk.CTkFont(size=11, weight="bold"),
                ).pack(side="right", padx=(0, 6))

            text = ctk.CTkFrame(body, fg_color="transparent")
            text.pack(side="left", fill="x", expand=True)
            ctk.CTkLabel(
                text, text=c["name"], text_color=TEXT,
                font=ctk.CTkFont(size=13, weight="bold"), anchor="w",
            ).pack(fill="x")
            info = f"{c['user']}@" if c["user"] else ""
            info += c["host"] + (f":{c['port']}" if c["port"] else "")
            ctk.CTkLabel(
                text, text=info, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=(2, 0))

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
