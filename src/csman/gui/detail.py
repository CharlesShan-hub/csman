"""主窗口右侧详情面板。"""

from __future__ import annotations

import os
import tkinter as tk

import customtkinter as ctk
from PIL import Image, ImageDraw

from .dialogs import _ghost_button
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD,
    CARD_HOVER,
    CARD_RADIUS,
    DANGER,
    DANGER_HOVER,
    DANGER_SOFT,
    MUTED,
    SELECTED,
    TEXT,
)


def _eye_icon_image(color: str, size: int = 48) -> Image.Image:
    """生成透明背景的小眼睛图标（眼眶 + 瞳孔）。

    用图片而不是 emoji：emoji 在深色背景上会变暗、字宽还带空白，
    图片可以精确裁剪、随主题上色，也能被 CTkImage 按 DPI 缩放。
    """
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse(
        (size * 0.10, size * 0.30, size * 0.90, size * 0.70),
        outline=color, width=max(2, size // 20),
    )
    r = size * 0.11
    cx = cy = size / 2
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=color)
    return img


class DetailMixin:
    """右侧详情：项目卡与脚本 / 连接 / 数据库 / 链接 / 密钥 / 打开方式分区。"""

    def _build_detail(self) -> None:
        self._show_hidden_scripts = False
        # 每个项目脚本卡片的可刷新控件，切眼睛时只更新这些，不重建整页（避免闪烁）
        self._script_views: dict[str, dict] = {}
        self.detail = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.detail.pack(side="left", fill="both", expand=True, padx=(8, 16), pady=12)
        self._empty_frame = ctk.CTkFrame(self.detail, fg_color="transparent")
        ctk.CTkLabel(
            self._empty_frame, text="← 选择一个项目查看详情",
            text_color=MUTED, font=ctk.CTkFont(size=13),
        ).pack(pady=80)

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
        if old is not None and old in self._project_buttons:
            self._style_project_button(self._project_buttons[old], False)
        if name in self._project_buttons:
            self._style_project_button(self._project_buttons[name], True)
        self._render_detail()

    def _render_detail(self) -> None:
        if self._detail_current is not None:
            self._detail_current.pack_forget()
            self._detail_current = None
        self._empty_frame.pack_forget()

        p = self._selected_project()
        if p is None:
            self._empty_frame.pack(fill="both", expand=True)
            return

        name = p["name"]
        sig = self._signature(p)
        frame = self._detail_cache.get(name)
        if frame is not None and self._detail_sigs.get(name) != sig:
            frame.destroy()
            self._detail_cache.pop(name, None)
            self._detail_sigs.pop(name, None)
            frame = None
        if frame is None:
            frame = ctk.CTkFrame(self.detail, fg_color="transparent")
            self._build_detail_content(frame, p)
            self._detail_cache[name] = frame
            self._detail_sigs[name] = sig

        frame.pack(fill="both", expand=True)
        self._detail_current = frame
        try:
            self.detail._parent_canvas.yview_moveto(0)
        except Exception:
            pass

    def _card(self, parent) -> ctk.CTkFrame:
        card = ctk.CTkFrame(parent, fg_color=CARD, corner_radius=CARD_RADIUS)
        card.pack(fill="x", pady=(0, 10))
        return card

    def _section(
        self, parent, title: str, on_add=None, count: int | str | None = None, extra=None
    ) -> ctk.CTkFrame:
        """卡片式分区：标题 + 数量 + 右侧附加按钮 / 可选 ＋，返回内容容器。"""
        card = self._card(parent)
        head = ctk.CTkFrame(card, fg_color="transparent")
        head.pack(fill="x", padx=16, pady=(12, 8))
        ctk.CTkLabel(
            head, text=title, font=ctk.CTkFont(size=14, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        if count is not None:
            ctk.CTkLabel(
                head, text=str(count), font=ctk.CTkFont(size=11), text_color=MUTED
            ).pack(side="left", padx=(6, 0))
        if extra is not None:
            extra(head)
        if on_add is not None:
            ctk.CTkButton(
                head, width=26, height=24, text="＋", fg_color="transparent",
                border_width=1, border_color=BORDER, text_color=MUTED,
                hover_color=CARD_HOVER, command=on_add,
            ).pack(side="right")
        body = ctk.CTkFrame(card, fg_color="transparent")
        body.pack(fill="x", padx=16, pady=(0, 14))
        return body

    @staticmethod
    def _empty(body, text: str) -> None:
        ctk.CTkLabel(
            body, text=text, text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        ).pack(fill="x", pady=(2, 4))

    def _primary_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
            font=ctk.CTkFont(size=12, weight="bold"), command=command,
        )

    def _secondary_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=command,
        )

    def _danger_button(self, parent, text: str, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text=text, width=92, height=30, corner_radius=8,
            fg_color=DANGER_SOFT, hover_color=DANGER_HOVER, text_color=DANGER,
            font=ctk.CTkFont(size=12), command=command,
        )

    def _build_detail_content(self, frame: ctk.CTkFrame, p: dict) -> None:
        # ---- 顶部项目卡 ----
        card = self._card(frame)
        inner = ctk.CTkFrame(card, fg_color="transparent")
        inner.pack(fill="x", padx=18, pady=16)

        title = ctk.CTkFrame(inner, fg_color="transparent")
        title.pack(fill="x")
        ctk.CTkLabel(
            title, text=p["name"], font=ctk.CTkFont(size=22, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(side="left")
        if p["group"]:
            ctk.CTkLabel(
                title, text=f"  {p['group']}  ", fg_color=SELECTED, corner_radius=6,
                text_color=ACCENT, font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(10, 0), pady=(4, 0))
        if not os.path.isdir(p["path"]):
            ctk.CTkLabel(
                title, text="  目录不存在", text_color=DANGER,
                font=ctk.CTkFont(size=11, weight="bold"),
            ).pack(side="left", padx=(8, 0), pady=(4, 0))
        if p["description"]:
            desc_label = ctk.CTkLabel(
                inner, text=p["description"], text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w", justify="left",
            )
            desc_label.pack(fill="x", pady=(6, 0))
            inner.bind(
                "<Configure>",
                lambda e, lb=desc_label: lb.configure(wraplength=max(240, e.width - 40)),
                add="+",
            )
        ctk.CTkLabel(
            inner, text=p["path"], text_color=MUTED,
            font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", pady=(4, 0))

        ops = ctk.CTkFrame(inner, fg_color="transparent")
        ops.pack(fill="x", pady=(12, 0))
        self._primary_button(ops, "编辑器打开", self.open_editor).pack(side="left")
        self._secondary_button(ops, "打开目录", self.open_folder).pack(side="left", padx=8)
        ctk.CTkButton(
            ops, text="修改信息", width=92, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self.open_edit_project_dialog,
        ).pack(side="left")
        self._danger_button(ops, "移出项目", self.remove_project_action).pack(
            side="right"
        )

        # ---- 脚本 ----
        all_scripts = p["scripts"]
        hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
        scripts = [
            s for s in all_scripts
            if self._show_hidden_scripts or not s.get("hidden")
        ]
        count_text = (
            f"{len(scripts)}/{len(all_scripts)}" if hidden_count else len(scripts)
        )

        def eye(head):
            # 始终显示：没有隐藏脚本时也保留按钮，方便知道这个开关在哪。
            # 同一只眼睛，蓝色=正在显示隐藏项，灰色=隐藏项未显示。
            count = ctk.CTkLabel(
                head, text=str(count_text),
                font=ctk.CTkFont(size=11), text_color=MUTED,
            )
            count.pack(side="left", padx=(6, 0))
            btn = ctk.CTkButton(
                head, width=28, height=26, text="",
                fg_color="transparent", border_width=1,
                hover_color=CARD_HOVER, corner_radius=8,
                command=self._toggle_hidden_scripts,
            )
            btn.pack(side="right")
            self._script_views[p["name"]] = {
                "body": None, "count": count, "eye": btn, "all": all_scripts,
            }
            self._apply_eye(btn)

        body = self._section(frame, "脚本", extra=eye)
        self._script_views[p["name"]]["body"] = body
        if scripts:
            # 先让项目卡和其余分区立刻显示，脚本网格等这一帧画完再填
            ctk.CTkLabel(
                body, text="加载脚本…", text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=2)
            frame.after(16, lambda b=body, a=all_scripts: self._render_script_body(b, a))
        elif all_scripts:
            self._empty(
                body,
                f"{hidden_count} 个脚本已隐藏 · 点右上角眼睛按钮显示",
            )
        else:
            self._empty(body, "在 justfile 里添加 recipe 后会自动出现")

        # ---- 连接 ----
        conns = p["connections"]
        body = self._section(frame, "连接", self.open_add_conn_dialog, len(conns))
        if conns:
            for c in conns:
                self._render_conn_row(body, c)
        else:
            self._empty(body, "还没有连接 · 点右上角 ＋ 从全局连接选择")

        # ---- 数据库 ----
        dbs = p["databases"]
        body = self._section(frame, "数据库", self.open_add_db_dialog, len(dbs))
        if dbs:
            for d in dbs:
                self._render_db_row(body, d)
        else:
            self._empty(body, "还没有数据库备忘 · 点右上角 ＋ 记录地址 / 账号 / 密码")

        # ---- 链接 ----
        sites = p["sites"]
        body = self._section(frame, "链接", self.open_add_site_dialog, len(sites))
        if sites:
            for s in sites:
                self._render_site_row(body, s)
        else:
            self._empty(body, "还没有链接 · 点右上角 ＋ 添加网址 / 文档 / 仓库")

        # ---- 密钥 ----
        secrets_list = p["secrets"]
        body = self._section(frame, "密钥", self.open_add_secret_dialog, len(secrets_list))
        if secrets_list:
            for key, s in secrets_list.items():
                self._render_secret_row(body, key, s)
        else:
            self._empty(body, "还没有密钥 · 点右上角 ＋ 记录密码，一键复制")

        # ---- 打开方式 ----
        opens = p["opens"]
        body = self._section(frame, "打开方式", self.open_add_open_dialog, len(opens))
        if opens:
            ctk.CTkLabel(
                body, text="勾选一项作为项目默认打开方式", text_color=MUTED,
                font=ctk.CTkFont(size=11), anchor="w",
            ).pack(fill="x", pady=(0, 2))
            default_var = ctk.StringVar(value=p.get("default_open", ""))
            for t in opens:
                self._render_open_row(body, t, default_var)
        else:
            self._empty(body, "还没配置 · 点右上角 ＋ 添加（编辑器 + 目录）")

    def _fill_scripts(self, body: ctk.CTkFrame, scripts: list[dict]) -> None:
        try:
            if not body.winfo_exists():
                return
        except Exception:
            return
        self._clear(body)
        grid = ctk.CTkFrame(body, fg_color="transparent")
        grid.pack(fill="x")
        for col in range(3):
            grid.grid_columnconfigure(col, weight=1, uniform="script")
        for i, s in enumerate(scripts):
            hidden = bool(s.get("hidden"))
            btn = ctk.CTkButton(
                grid,
                text=("👁\ufe0e  " if hidden else "▶  ") + s["name"],
                height=30, corner_radius=8, anchor="w", fg_color="transparent",
                border_width=1, border_color=BORDER,
                text_color=MUTED if hidden else TEXT, hover_color=CARD_HOVER,
                # 隐藏项用 Segoe UI Symbol 渲染灰色单色眼睛，和右上角开关保持一致
                font=(
                    ctk.CTkFont(family="Segoe UI Symbol", size=12)
                    if hidden else ctk.CTkFont(size=12)
                ),
                command=lambda ss=s: self.run_script(ss["name"]),
            )
            btn.grid(row=i // 3, column=i % 3, sticky="ew", padx=3, pady=3)
            # 右键菜单：隐藏 / 取消隐藏（左键仍是运行）
            for seq in ("<Button-3>", "<Button-2>"):
                btn.bind(seq, lambda e, ss=s: self._show_script_menu(e, ss))

    def _show_script_menu(self, event, script: dict) -> None:
        hidden = bool(script.get("hidden"))
        self._popup_menu(
            event.x_root, event.y_root,
            [(
                "取消隐藏" if hidden else "隐藏",
                lambda: self.set_script_hidden(script["name"], not hidden),
            )],
        )

    def _popup_menu(self, x: int, y: int, items: list[tuple[str, object]]) -> None:
        """主题化右键菜单。

        系统自带的 tk.Menu 在 Windows 上无视 fg/bg 配色，只有一块浅灰方块，
        和深色界面很割裂；这里用无边框 Toplevel + CTk 按钮自绘一个。
        """
        top = tk.Toplevel(self)
        top.overrideredirect(True)
        top.attributes("-topmost", True)
        top.configure(bg=CARD)
        frame = ctk.CTkFrame(
            top, fg_color=CARD, corner_radius=8, border_width=1, border_color=BORDER
        )
        frame.pack(fill="both", expand=True)

        def close(_: object = None) -> None:
            try:
                self.unbind("<Button-1>", self._menu_bind)
            except Exception:
                pass
            try:
                top.grab_release()
            except Exception:
                pass
            top.destroy()

        for i, (label, cmd) in enumerate(items):
            def run(c=cmd) -> None:
                close()
                c()
            ctk.CTkButton(
                frame, text=label, width=132, height=32, corner_radius=6,
                anchor="w", fg_color="transparent", hover_color=CARD_HOVER,
                text_color=TEXT, font=ctk.CTkFont(size=12), command=run,
            ).pack(fill="x", padx=4, pady=(4 if i == 0 else 0, 4))

        top.update_idletasks()
        w, h = top.winfo_reqwidth(), top.winfo_reqheight()
        x = min(x, top.winfo_screenwidth() - w - 8)
        y = min(y, top.winfo_screenheight() - h - 8)
        top.geometry(f"+{max(0, x)}+{max(0, y)}")
        # 点主窗口任意处即关闭（菜单是独立 Toplevel，内部点击不会冒泡到这里）
        self._menu_bind = self.bind("<Button-1>", close, add="+")
        top.bind("<Escape>", close)
        top.focus_force()

    def _apply_eye(self, btn: ctk.CTkButton) -> None:
        """按当前开关状态更新眼睛图标与边框颜色（不碰其它控件）。"""
        showing = self._show_hidden_scripts
        color = ACCENT if showing else MUTED
        icon = ctk.CTkImage(
            light_image=_eye_icon_image(color),
            dark_image=_eye_icon_image(color),
            size=(18, 18),
        )
        btn.configure(image=icon, border_color=ACCENT if showing else BORDER)

    def _visible_scripts(self, all_scripts: list[dict]) -> list[dict]:
        return [
            s for s in all_scripts
            if self._show_hidden_scripts or not s.get("hidden")
        ]

    def _render_script_body(self, body, all_scripts: list[dict]) -> None:
        """只重画脚本卡片正文，切换眼睛时不会重建整页。"""
        try:
            if not body.winfo_exists():
                return
        except Exception:
            return
        hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
        scripts = self._visible_scripts(all_scripts)
        self._clear(body)
        if scripts:
            self._fill_scripts(body, scripts)
        elif all_scripts:
            self._empty(body, f"{hidden_count} 个脚本已隐藏 · 点右上角眼睛按钮显示")
        else:
            self._empty(body, "在 justfile 里添加 recipe 后会自动出现")

    def _toggle_hidden_scripts(self) -> None:
        self._show_hidden_scripts = not self._show_hidden_scripts
        for view in self._script_views.values():
            try:
                if not view["body"].winfo_exists():
                    continue
            except Exception:
                continue
            self._apply_eye(view["eye"])
            hidden_count = sum(1 for s in view["all"] if s.get("hidden"))
            count = len(self._visible_scripts(view["all"]))
            view["count"].configure(
                text=str(f"{count}/{len(view['all'])}" if hidden_count else count)
            )
            self._render_script_body(view["body"], view["all"])

    def _render_conn_row(self, parent, c: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda nn=c["name"]: self.remove_conn(nn)).pack(side="right")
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
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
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

        _ghost_button(row, "✕", lambda nn=s["name"]: self.remove_site(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda ss=s: self.edit_site(ss)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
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

    def _render_db_row(self, parent, d: dict) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=3)

        _ghost_button(row, "✕", lambda nn=d["name"]: self.remove_db(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda dd=d: self.edit_db(dd)).pack(side="right")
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

        _ghost_button(row, "✕", lambda kk=key: self.remove_secret(kk)).pack(side="right")
        _ghost_button(row, "✎", lambda kk=key, ss=s: self.edit_secret(kk, ss)).pack(side="right")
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
            command=lambda v=default_var: self._on_open_default_toggle(v),
        ).pack(side="left", padx=(0, 8))

        _ghost_button(row, "✕", lambda nn=t["name"]: self.remove_open(nn)).pack(side="right")
        _ghost_button(row, "✎", lambda tt=t: self.edit_open(tt)).pack(side="right")
        ctk.CTkButton(
            row, text="打开", width=64, height=28, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color="#ffffff",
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
