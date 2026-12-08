"""详情 · 资源行：连接、链接、数据库、密钥、打开方式。"""

from __future__ import annotations

import customtkinter as ctk

from ...row_actions import inline_actions, ordered_actions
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
    # 行尾操作按钮统一尺寸，保证各分区图标落在同一列
    _ROW_BTN = dict(width=32, height=28, corner_radius=8, fg_color="transparent")

    def _row_icon(
        self, parent, name: str, color: str, command, hint: str,
        *, hover: str = CARD_HOVER, size: int = 15,
    ) -> ctk.CTkButton:
        btn = ctk.CTkButton(
            parent, text="", image=icon(name, color, size),
            hover_color=hover, command=command, **self._ROW_BTN,
        )
        btn.bind("<Enter>", lambda _e: self.set_hint(hint))
        btn.bind("<Leave>", lambda _e: self.set_hint(""))
        return btn

    def _render_row_actions(self, row, kind: str, handlers: dict) -> None:
        """按配置把动作放到行尾图标或「…」菜单；handlers 只包含当前实际可用的动作。"""
        actions = [
            a for a in ordered_actions(getattr(self, "_row_cfg", {}), kind)
            if a["id"] in handlers
        ]
        inline = inline_actions(getattr(self, "_row_cfg", {}), kind)
        import_item = ("导入 YAML", self.open_import_yaml_dialog, "file-text")

        menu = []
        has_import = False
        for action in actions:
            if action["id"] in inline:
                # 「导入 YAML」跟着「导出 YAML」走：导出放到行内时，导入仍留在菜单位置
                if action["id"] == "export":
                    menu.append(import_item)
                    has_import = True
                continue
            extra = [action["icon"]]
            if action.get("danger"):
                extra.append("danger")
            menu.append((action["label"], handlers[action["id"]], *extra))
            if action["id"] == "export":
                menu.append(import_item)
                has_import = True
        if menu and not has_import:
            menu.append(import_item)
        if menu:
            self._row_more_button(row, menu).pack(side="right", padx=(0, 4))

        for action in reversed(actions):
            if action["id"] not in inline:
                continue
            if action.get("danger"):
                color = DANGER
            elif action.get("accent"):
                color = ACCENT
            else:
                color = TEXT
            self._row_icon(
                row, action["icon"], color, handlers[action["id"]],
                action.get("hint") or action["label"],
                hover=SELECTED if action.get("accent") else CARD_HOVER,
            ).pack(side="right", padx=(0, 4))

    def _render_conn_row(self, parent, c: dict, name_w: int = 0) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        handlers = {
            "connect": lambda nn=c["name"]: self.connect_ssh(nn),
            "copy_command": lambda: self.copy_conn_command(c),
            "edit": lambda: self.edit_conn(c),
            "export": lambda: self.export_conn_yaml(c),
            "remove": lambda nn=c["name"]: self.remove_conn(nn),
        }
        if c.get("has_password"):
            handlers["copy_password"] = lambda nn=c["name"]: self.copy_conn_password(nn)
        self._render_row_actions(row, "connection", handlers)

        info = f"{c['user']}@" if c["user"] else ""
        info += c["host"] + (f":{c['port']}" if c["port"] else "")
        info_box = ctk.CTkFrame(row, fg_color="transparent")
        info_box.pack(side="left", fill="x", expand=True)
        info_box.grid_columnconfigure(0, minsize=name_w)
        info_box.grid_columnconfigure(1, weight=1)
        ctk.CTkLabel(
            info_box, text=c["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).grid(row=0, column=0, sticky="w")
        ctk.CTkLabel(
            info_box, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).grid(row=0, column=1, sticky="w")

    def _row_more_button(self, parent, items: list[tuple]) -> ctk.CTkButton:
        """资源行统一的「…」入口：灰色弱化，放编辑 / 移出这类低频操作。"""
        hint = "更多 · " + " / ".join(item[0] for item in items)
        btn = self._row_icon(
            parent, "ellipsis", MUTED, lambda: None, hint, size=14,
        )
        btn.configure(
            command=lambda b=btn: self._popup_menu(
                b.winfo_rootx(),
                b.winfo_rooty() + b.winfo_height() + 6,
                items,
            )
        )
        return btn

    def _render_site_row(self, parent, s: dict, name_w: int = 0) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        handlers = {
            "open": lambda nn=s["name"]: self.open_site(nn),
            "edit": lambda ss=s: self.edit_site(ss),
            "export": lambda ss=s: self.export_site_yaml(ss),
            "remove": lambda nn=s["name"]: self.remove_site(nn),
        }
        self._render_row_actions(row, "site", handlers)

        info = s["url"] + (f"  ·  {s['description']}" if s["description"] else "")
        info_box = ctk.CTkFrame(row, fg_color="transparent")
        info_box.pack(side="left", fill="x", expand=True)
        info_box.grid_columnconfigure(0, minsize=name_w)
        info_box.grid_columnconfigure(1, weight=1)
        ctk.CTkLabel(
            info_box, text=s["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).grid(row=0, column=0, sticky="w")
        ctk.CTkLabel(
            info_box, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).grid(row=0, column=1, sticky="w")

    def _render_tunnel_row(self, parent, t: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        handlers = {
            "play": lambda nn=t["name"]: self.start_tunnel(nn),
            "export": lambda tt=t: self.export_tunnel_yaml(tt),
            "remove": lambda nn=t["name"]: self.remove_tunnel(nn),
        }
        self._render_row_actions(row, "tunnel", handlers)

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

        handlers = {
            "copy_address": lambda nn=d["name"]: self.copy_db_address(nn),
            "edit": lambda dd=d: self.edit_db(dd),
            "export": lambda dd=d: self.export_db_yaml(dd),
            "remove": lambda nn=d["name"]: self.remove_db(nn),
        }
        if d.get("has_password"):
            handlers["copy_password"] = lambda nn=d["name"]: self.copy_db_password(nn)
        self._render_row_actions(row, "database", handlers)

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

        handlers = {
            "edit": lambda kk=key, ss=s: self.edit_secret(kk, ss),
            "export": lambda kk=key, ss=s: self.export_secret_yaml(kk, ss),
            "remove": lambda kk=key: self.remove_secret(kk),
        }
        if s.get("has_value"):
            handlers["copy_password"] = lambda kk=key: self.copy_secret(kk)
        self._render_row_actions(row, "secret", handlers)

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

    def _render_open_row(
        self, parent, t: dict, default_var: ctk.StringVar, name_w: int = 0
    ) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        check = ctk.CTkCheckBox(
            row, width=22, text="", variable=default_var,
            onvalue=t["name"], offvalue="",
            checkbox_width=18, checkbox_height=18,
            border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
            checkmark_color=ON_ACCENT,
            command=lambda v=default_var: self._on_open_default_toggle(v),
        )
        check.bind("<Enter>", lambda _e: self.set_hint("勾选一项作为项目默认打开方式"))
        check.bind("<Leave>", lambda _e: self.set_hint(""))
        check.pack(side="left", padx=(0, 8))

        handlers = {
            "open": lambda nn=t["name"]: self.open_with(nn),
            "edit": lambda tt=t: self.edit_open(tt),
            "export": lambda tt=t: self.export_open_yaml(tt),
            "remove": lambda nn=t["name"]: self.remove_open(nn),
        }
        self._render_row_actions(row, "open", handlers)

        info = t["dir"] or "(项目根)"
        if t["editor"]:
            info += f"  ·  {t['editor']}"
        info_box = ctk.CTkFrame(row, fg_color="transparent")
        info_box.pack(side="left", fill="x", expand=True)
        info_box.grid_columnconfigure(0, minsize=name_w)
        info_box.grid_columnconfigure(1, weight=1)
        ctk.CTkLabel(
            info_box, text=t["name"], text_color=TEXT,
            font=ctk.CTkFont(size=13), anchor="w",
        ).grid(row=0, column=0, sticky="w")
        ctk.CTkLabel(
            info_box, text=info, text_color=MUTED,
            font=ctk.CTkFont(size=12), anchor="w",
        ).grid(row=0, column=1, sticky="w")
