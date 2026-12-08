"""详情 · 脚本区：脚本网格、隐藏开关与右键菜单。"""

from __future__ import annotations

import tkinter as tk

import customtkinter as ctk

from ..icons import icon
from ..theme import ACCENT, BORDER, CARD, CARD_HOVER, DANGER, MUTED, TEXT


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
            # 事件发生时再读，备注保存后不用重建卡片也能立即生效
            btn.bind("<Enter>", lambda e, ss=s: self._show_script_hint(ss))
            btn.bind("<Leave>", lambda e: self.set_hint(""))

    def _show_script_hint(self, script: dict) -> None:
        note = (script.get("description") or "").strip()
        self.set_hint(f"{script['name']} · {note}" if note else script["cmd"])

    def _show_script_menu(self, event, script: dict) -> None:
        hidden = bool(script.get("hidden"))
        note = (script.get("description") or "").strip()
        self._popup_menu(
            event.x_root, event.y_root,
            [
                (
                    "编辑备注…" if note else "添加备注…",
                    lambda: self.edit_script_note(script),
                    "file-text",
                ),
                (
                    "取消隐藏" if hidden else "隐藏",
                    lambda: self.set_script_hidden(script["name"], not hidden),
                    "eye" if hidden else "eye-off",
                ),
            ],
        )

    def _popup_menu(self, x: int, y: int, items: list[tuple[str, object]]) -> None:
        """主题化右键菜单。

        系统自带的 tk.Menu 在 Windows 上无视 fg/bg 配色，只有一块浅灰方块，
        和深色界面很割裂；这里用无边框 Toplevel + CTk 按钮自绘一个。
        同一时间只保留一个菜单；items 里某项的值是列表时，渲染成二级菜单。
        """
        self._close_menu()

        def close_all(_: object = None) -> None:
            self._close_menu()

        root = self._build_menu_window(x, y, items, close_all)
        self._menu = root
        self._menus = [root]

        def on_click(event) -> None:
            # 菜单内部的点击交给按钮自己的 ButtonRelease，点外面才关
            try:
                if event.widget.winfo_toplevel() in self._menus:
                    return
            except Exception:
                pass
            close_all()

        def arm() -> None:
            # 等当前点击事件走完再全局监听左键，避免打开菜单的那一下把菜单关上
            if self._menu is root:
                self.bind_all("<Button-1>", on_click)

        self.after_idle(arm)
        root.bind("<Escape>", close_all)
        root.bind("<FocusOut>", close_all)  # 点到别的窗口（包括别的应用）也关掉
        root.focus_force()

    def _build_menu_window(
        self, x: int, y: int, items: list[tuple[str, object]], close_all,
        *, flip_from: int | None = None,
    ) -> tk.Toplevel:
        """建一个菜单窗口；flip_from 给了就表示是二级菜单，右边放不下时翻到左侧。"""
        top = tk.Toplevel(self)
        top.overrideredirect(True)
        top.attributes("-topmost", True)
        top.configure(bg=CARD)
        frame = ctk.CTkFrame(
            top, fg_color=CARD, corner_radius=8, border_width=1, border_color=BORDER
        )
        frame.pack(fill="both", expand=True)

        for i, (label, cmd, *extra) in enumerate(items):
            has_sub = isinstance(cmd, list)
            danger = "danger" in extra
            icon_name = next(
                (e for e in extra if isinstance(e, str) and e != "danger"), None
            )
            color = DANGER if danger else TEXT
            btn = ctk.CTkButton(
                frame, text=f"{label}  ›" if has_sub else label, width=150,
                height=32, corner_radius=6, anchor="w", fg_color="transparent",
                hover_color=CARD_HOVER, text_color=color,
                image=icon(icon_name, color, 14) if icon_name else None,
                compound="left" if icon_name else "center",
                font=ctk.CTkFont(size=12),
            )
            btn.pack(fill="x", padx=4, pady=(4 if i == 0 else 0, 4))
            if has_sub:
                # 鼠标移上去就展开二级菜单，点击也行
                btn.configure(
                    command=lambda b=btn, sub=cmd: self._open_submenu(b, sub, close_all)
                )
                btn.bind(
                    "<Enter>",
                    lambda _e, b=btn, sub=cmd: self._open_submenu(b, sub, close_all),
                )
                btn.bind("<Leave>", lambda _e: self._schedule_submenu_close())
            else:
                def run(c=cmd) -> None:
                    close_all()
                    c()

                btn.configure(command=run)
                btn.bind("<Enter>", lambda _e: self._schedule_submenu_close())

        top.update_idletasks()
        w, h = top.winfo_reqwidth(), top.winfo_reqheight()
        if flip_from is not None and x + w > top.winfo_screenwidth() - 8:
            x = flip_from - w - 2
        x = min(max(0, x), top.winfo_screenwidth() - w - 8)
        y = min(max(0, y), top.winfo_screenheight() - h - 8)
        top.geometry(f"+{x}+{y}")
        return top

    def _open_submenu(self, btn, items: list[tuple[str, object]], close_all) -> None:
        if self._menu is None:
            return
        if self._submenu is not None and self._submenu_for is btn:
            self._cancel_submenu_close()
            return
        self._cancel_submenu_close()
        self._close_submenu()

        sub = self._build_menu_window(
            btn.winfo_rootx() + btn.winfo_width() + 2,
            btn.winfo_rooty(),
            items,
            close_all,
            flip_from=btn.winfo_rootx(),
        )
        self._menus.append(sub)
        self._submenu = sub
        self._submenu_for = btn

        # 指针停在二级菜单里不算离开；离开后稍等一下再关，留出斜着移过去的时间
        try:
            frame = sub.winfo_children()[0]
            widgets = [sub, frame, *frame.winfo_children()]
        except Exception:
            widgets = [sub]
        for widget in widgets:
            widget.bind("<Enter>", lambda _e: self._cancel_submenu_close())
            widget.bind("<Leave>", lambda _e: self._schedule_submenu_close())

    def _schedule_submenu_close(self) -> None:
        self._cancel_submenu_close()
        if self._submenu is not None:
            self._submenu_after = self.after(260, self._close_submenu)

    def _cancel_submenu_close(self) -> None:
        after_id = getattr(self, "_submenu_after", None)
        self._submenu_after = None
        if after_id is not None:
            try:
                self.after_cancel(after_id)
            except Exception:
                pass

    def _close_submenu(self) -> None:
        sub = self._submenu
        self._submenu = None
        self._submenu_for = None
        if sub is None:
            return
        try:
            self._menus.remove(sub)
        except ValueError:
            pass
        try:
            sub.destroy()
        except Exception:
            pass

    def _close_menu(self) -> None:
        self._cancel_submenu_close()
        menus = getattr(self, "_menus", [])
        self._menus = []
        self._menu = None
        self._submenu = None
        self._submenu_for = None
        if not menus:
            return
        try:
            self.unbind_all("<Button-1>")
        except Exception:
            pass
        for top in menus:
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

    def _render_scripts(self, project_name: str, all_scripts: list[dict]) -> None:
        """只重画当前项目的脚本正文，分区卡片本身不动。"""
        # 切换很快时，旧项目排队的回调直接丢弃
        if self.selected_name != project_name:
            return
        body = self._script_body
        try:
            if not body.winfo_exists():
                return
        except Exception:
            return
        self._clear(body)
        scripts = self._visible_scripts(all_scripts)
        if scripts:
            self._fill_scripts(body, scripts)
        elif all_scripts:
            hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
            self._empty(body, f"{hidden_count} 个脚本已隐藏 · 点右上角眼睛按钮显示")
        else:
            self._empty(body, "在 justfile 里添加 recipe 后会自动出现")

    def _toggle_hidden_scripts(self) -> None:
        self._show_hidden_scripts = not self._show_hidden_scripts
        p = self._selected_project()
        if p is None:
            return
        self._apply_eye(self._eye_btn)
        all_scripts = p["scripts"]
        hidden_count = sum(1 for s in all_scripts if s.get("hidden"))
        shown = len(self._visible_scripts(all_scripts))
        self._script_count.configure(
            text=str(f"{shown}/{len(all_scripts)}" if hidden_count else shown)
        )
        self._render_scripts(p["name"], all_scripts)
