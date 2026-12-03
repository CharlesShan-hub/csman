"""详情 · 脚本区：脚本网格、隐藏开关与右键菜单。"""

from __future__ import annotations

import tkinter as tk

import customtkinter as ctk

from ..icons import icon
from ..theme import ACCENT, BORDER, CARD, CARD_HOVER, MUTED, TEXT


class ScriptsMixin:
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
                text=f"  {s['name']}",
                image=icon("eye-off" if hidden else "play", MUTED if hidden else TEXT, 13),
                compound="left",
                height=30, corner_radius=8, anchor="w", fg_color="transparent",
                border_width=1, border_color=BORDER,
                text_color=MUTED if hidden else TEXT, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12),
                command=lambda ss=s: self.run_script(ss["name"]),
            )
            btn.grid(row=i // 3, column=i % 3, sticky="ew", padx=3, pady=3)
            # 右键菜单：备注 / 隐藏（左键仍是运行）
            for seq in ("<Button-3>", "<Button-2>"):
                btn.bind(seq, lambda e, ss=s: self._show_script_menu(e, ss))
            # 悬浮时在底部状态栏显示备注；没有备注就显示命令
            note = (s.get("description") or "").strip()
            hint = f"{s['name']} · {note}" if note else s["cmd"]
            btn.bind("<Enter>", lambda e, h=hint: self.set_hint(h))
            btn.bind("<Leave>", lambda e: self.set_hint(""))

    def _show_script_menu(self, event, script: dict) -> None:
        hidden = bool(script.get("hidden"))
        note = (script.get("description") or "").strip()
        self._popup_menu(
            event.x_root, event.y_root,
            [
                (
                    "编辑备注…" if note else "添加备注…",
                    lambda: self.edit_script_note(script),
                ),
                (
                    "取消隐藏" if hidden else "隐藏",
                    lambda: self.set_script_hidden(script["name"], not hidden),
                ),
            ],
        )

    def _popup_menu(self, x: int, y: int, items: list[tuple[str, object]]) -> None:
        """主题化右键菜单。

        系统自带的 tk.Menu 在 Windows 上无视 fg/bg 配色，只有一块浅灰方块，
        和深色界面很割裂；这里用无边框 Toplevel + CTk 按钮自绘一个。
        同一时间只保留一个菜单：再次弹出会先关掉旧的。
        """
        self._close_menu()

        top = tk.Toplevel(self)
        self._menu = top
        top.overrideredirect(True)
        top.attributes("-topmost", True)
        top.configure(bg=CARD)
        frame = ctk.CTkFrame(
            top, fg_color=CARD, corner_radius=8, border_width=1, border_color=BORDER
        )
        frame.pack(fill="both", expand=True)

        def close(_: object = None) -> None:
            self._close_menu()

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

        def arm() -> None:
            # 等当前点击事件走完再全局监听左键，避免打开菜单的那一下把菜单关上
            if self._menu is top:
                self.bind_all("<Button-1>", close)

        self.after_idle(arm)
        top.bind("<Escape>", close)
        top.bind("<FocusOut>", close)  # 点到别的窗口（包括别的应用）也关掉
        top.focus_force()

    def _close_menu(self) -> None:
        top = getattr(self, "_menu", None)
        if top is None:
            return
        self._menu = None
        try:
            self.unbind_all("<Button-1>")
        except Exception:
            pass
        try:
            top.destroy()
        except Exception:
            pass

    def _apply_eye(self, btn: ctk.CTkButton) -> None:
        """按当前开关状态更新眼睛图标与边框颜色（不碰其它控件）。"""
        showing = self._show_hidden_scripts
        color = ACCENT if showing else MUTED
        btn.configure(
            image=icon("eye" if showing else "eye-off", color, 14),
            border_color=ACCENT if showing else BORDER,
        )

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
