"""深色风格的提示 / 确认弹窗，替代 tkinter 默认 messagebox。

默认 messagebox 是系统浅色窗口，和 GUI 主题不一致；这里统一成卡片式弹窗。
文件选择仍用系统对话框（原生体验更稳）。
"""

from __future__ import annotations

import customtkinter as ctk

from .icons import icon
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    DANGER,
    DANGER_HOVER,
    MUTED,
    ON_ACCENT,
    TEXT,
    WARN,
)

_ICONS = {
    "info": ("info", ACCENT),
    "warn": ("triangle-alert", WARN),
    "error": ("x", DANGER),
}


class _MessageDialog(ctk.CTkToplevel):
    def __init__(
        self, master, message: str, title: str, kind: str,
        confirm: bool = False, danger: bool = False,
        ok_text: str = "确定", cancel_text: str = "取消",
    ):
        super().__init__(master)
        self.result = False
        self._drag_offset: tuple[int, int] | None = None
        self.title(title)
        self.configure(fg_color=BG)
        self.resizable(False, False)
        self.overrideredirect(True)  # 去掉系统标题栏，只留自绘卡片
        try:
            # 圆角之外的底色透明（Windows 支持；失败就保留深色底）
            self.attributes("-transparentcolor", BG)
        except Exception:
            pass

        icon_name, icon_color = _ICONS.get(kind, _ICONS["info"])
        # 先粗略摆好位置，等内容建完再按实际高度收紧（避免底部留一大片空白）
        self._place(master, 460, 200)

        card = ctk.CTkFrame(
            self, fg_color=CARD, corner_radius=12,
            border_width=1, border_color=BORDER,
        )
        card.pack(fill="both", expand=True, padx=12, pady=12)

        head = ctk.CTkFrame(card, fg_color="transparent")
        head.pack(fill="x", padx=18, pady=(16, 4))
        ctk.CTkButton(
            head, text="", image=icon("x", MUTED, 14),
            width=24, height=24, corner_radius=6,
            fg_color="transparent", hover_color=CARD_HOVER,
            command=self._cancel,
        ).pack(side="right")
        icon_label = ctk.CTkLabel(
            head, text="", width=22, image=icon(icon_name, icon_color, 20),
        )
        icon_label.pack(side="left")
        title_label = ctk.CTkLabel(
            head, text=title, text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=15, weight="bold"),
        )
        title_label.pack(side="left", padx=(8, 0))
        # 没有系统标题栏，拖动只能自己实现（按住标题区域移动）
        for w in (head, icon_label, title_label):
            w.bind("<ButtonPress-1>", self._drag_start)
            w.bind("<B1-Motion>", self._drag)

        ctk.CTkLabel(
            card, text=message, text_color=TEXT, anchor="w", justify="left",
            wraplength=380, font=ctk.CTkFont(size=12),
        ).pack(fill="x", padx=20, pady=(4, 8))

        footer = ctk.CTkFrame(card, fg_color="transparent")
        footer.pack(fill="x", padx=18, pady=(0, 14))
        ctk.CTkButton(
            footer, text=ok_text, width=88, height=30, corner_radius=8,
            fg_color=DANGER if danger else ACCENT,
            hover_color=DANGER_HOVER if danger else ACCENT_HOVER,
            text_color="#ffffff" if danger else ON_ACCENT, font=ctk.CTkFont(size=12, weight="bold"),
            command=self._ok,
        ).pack(side="right")
        if confirm:
            ctk.CTkButton(
                footer, text=cancel_text, width=88, height=30, corner_radius=8,
                fg_color="transparent", border_width=1, border_color=BORDER,
                text_color=MUTED, hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=12), command=self._cancel,
            ).pack(side="right", padx=(0, 8))

        # 按内容的实际请求高度定窗口大小，短消息不会拖着一截空白
        self.update_idletasks()
        self._place(master, 460, min(440, card.winfo_reqheight() + 24))

        self.bind("<Return>", lambda _e: self._ok())
        self.bind("<Escape>", lambda _e: self._cancel())
        self.protocol("WM_DELETE_WINDOW", self._cancel)
        self.after(60, self._grab)

    def _place(self, master, width: int, height: int) -> None:
        try:
            master.update_idletasks()
            x = master.winfo_rootx() + (master.winfo_width() - width) // 2
            y = master.winfo_rooty() + (master.winfo_height() - height) // 3
        except Exception:
            x = y = 200
        self.geometry(f"{width}x{height}+{max(0, x)}+{max(0, y)}")

    def _drag_start(self, event) -> None:
        self._drag_offset = (event.x_root - self.winfo_x(), event.y_root - self.winfo_y())

    def _drag(self, event) -> None:
        if self._drag_offset is None:
            return
        x = event.x_root - self._drag_offset[0]
        y = event.y_root - self._drag_offset[1]
        self.geometry(f"+{x}+{y}")

    def _grab(self) -> None:
        if not self.winfo_exists():
            return
        self.transient(self.master)
        self.attributes("-topmost", True)
        self.lift()
        self.focus_force()
        self.grab_set()

    def _ok(self) -> None:
        self.result = True
        self.destroy()

    def _cancel(self) -> None:
        self.result = False
        self.destroy()


def _show(master, message: str, title: str, kind: str) -> None:
    dialog = _MessageDialog(master, message, title, kind)
    master.wait_window(dialog)
    _restore_grab(master)


def show_info(master, message: str, title: str = "csman") -> None:
    _show(master, message, title, "info")


def show_warning(master, message: str, title: str = "csman") -> None:
    _show(master, message, title, "warn")


def show_error(master, message: str, title: str = "csman") -> None:
    _show(master, message, title, "error")


def ask_yes_no(
    master, message: str, title: str = "csman",
    danger: bool = False, ok_text: str = "确定",
) -> bool:
    dialog = _MessageDialog(
        master, message, title, "error" if danger else "info",
        confirm=True, danger=danger, ok_text=ok_text,
    )
    master.wait_window(dialog)
    _restore_grab(master)
    return dialog.result


def _restore_grab(master) -> None:
    """关闭提示框后，把输入独占还给原来的设置 / 表单弹窗。"""
    try:
        if master.winfo_exists() and isinstance(master, ctk.CTkToplevel):
            master.grab_set()
            master.focus_force()
    except Exception:
        pass
