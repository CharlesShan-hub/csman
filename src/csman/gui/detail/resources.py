"""详情 · 资源行：连接、链接、数据库、密钥、打开方式。"""

from __future__ import annotations

import customtkinter as ctk

from ..dialogs import _ghost_button
from ..icons import icon
from ..theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD_HOVER,
    DANGER,
    MUTED,
    ON_ACCENT,
    SELECTED,
    TEXT,
)


class ResourcesMixin:
    def _render_conn_row(self, parent, c: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "x", lambda nn=c["name"]: self.remove_conn(nn)).pack(side="right")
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
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=ACCENT, hover_color=SELECTED,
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

        _ghost_button(row, "x", lambda nn=s["name"]: self.remove_site(nn)).pack(side="right")
        _ghost_button(row, "pencil", lambda ss=s: self.edit_site(ss)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=ACCENT, hover_color=SELECTED,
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

    def _render_tunnel_row(self, parent, t: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        ctk.CTkButton(
            row, text="", image=icon("x", DANGER, 14),
            width=32, height=26, corner_radius=8, fg_color="transparent",
            hover_color=CARD_HOVER,
            command=lambda nn=t["name"]: self.remove_tunnel(nn),
        ).pack(side="right")
        ctk.CTkButton(
            row, text="", image=icon("play", ACCENT, 14),
            width=32, height=26, corner_radius=8, fg_color="transparent",
            hover_color=CARD_HOVER,
            command=lambda nn=t["name"]: self.start_tunnel(nn),
        ).pack(side="right")

        ctk.CTkLabel(
            row, text=t["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).pack(side="left")
        ctk.CTkLabel(
            row, text=t["config"], text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).pack(side="left", padx=(8, 0), fill="x", expand=True)

    def _render_db_row(self, parent, d: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "x", lambda nn=d["name"]: self.remove_db(nn)).pack(side="right")
        _ghost_button(row, "pencil", lambda dd=d: self.edit_db(dd)).pack(side="right")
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

        _ghost_button(row, "x", lambda kk=key: self.remove_secret(kk)).pack(side="right")
        _ghost_button(row, "pencil", lambda kk=key, ss=s: self.edit_secret(kk, ss)).pack(side="right")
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
            checkmark_color=ON_ACCENT,
            command=lambda v=default_var: self._on_open_default_toggle(v),
        ).pack(side="left", padx=(0, 8))

        _ghost_button(row, "x", lambda nn=t["name"]: self.remove_open(nn)).pack(side="right")
        _ghost_button(row, "pencil", lambda tt=t: self.edit_open(tt)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=ACCENT, hover_color=SELECTED,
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
