"""通用表单弹窗基类与辅助函数。

FormDialog 是通用表单基类：子类只需声明字段列表和提交回调，
输入框生成、必填校验、目录/文件浏览、置顶等样板都在基类处理。
"""

from __future__ import annotations

import os
from tkinter import filedialog

import customtkinter as ctk

from .icons import icon
from .message import show_warning
from .theme import (
    ACCENT,
    ACCENT_HOVER,
    BG,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    ON_ACCENT,
    TEXT,
)


def _make_modal(dialog: ctk.CTkToplevel) -> None:
    """让弹窗置顶、抢焦点并独占输入。

    Windows 下 Toplevel 默认会被主窗口盖住，必须显式 transient + topmost + lift。
    """
    # 弹窗也用当前图标：顺带让 CTkToplevel 跳过 200ms 后自带的蓝色图标覆盖
    ico = getattr(dialog.master, "_logo_ico", None)
    if ico:
        try:
            dialog.iconbitmap(ico)
        except Exception:
            pass
    dialog.transient(dialog.master)
    dialog.attributes("-topmost", True)

    def _pin() -> None:
        dialog.attributes("-topmost", True)
        dialog.lift()
        dialog.focus_force()
        dialog.grab_set()

    dialog.after(200, _pin)


def _ghost_button(parent, name: str, command) -> ctk.CTkButton:
    """行内幽灵按钮：name 是图标名（x 移出 / pencil 编辑），找不到图标时当文字用。"""
    image = icon(name, MUTED, 14)
    return ctk.CTkButton(
        parent, text="" if image is not None else name, image=image,
        width=32 if image is not None else 44, height=26, corner_radius=8,
        fg_color="transparent", text_color=MUTED, hover_color=CARD_HOVER,
        font=ctk.CTkFont(size=12), command=command,
    )


# ---------- 通用表单弹窗 ----------


class FormDialog(ctk.CTkToplevel):
    """表单弹窗基类。

    fields: [(键名, 标签, 初始值, 控件类型)]，控件类型：
        text     单行输入
        password 密码输入（显示 ●）
        dir      目录输入 + 浏览按钮
        file     文件输入 + 浏览按钮（选 exe / lnk）
        combo    下拉选择（选项在 combo_options[键名] 里，只能选不能输）
        combo_edit 可输入的下拉（预设选项在 combo_options 里，也能自己填）
        multiline 多行文本
        check    勾选框（值为 bool）
    required 里的键不能为空；readonly 里的键置灰（编辑时名字不可改）。
    validate(values) 返回错误文案（None 表示通过），用于必填之外的校验。
    提交时调用 on_submit(values: dict[str, object])。
    """

    def __init__(
        self,
        master,
        title: str,
        on_submit,
        fields: list[tuple[str, str, object, str]],
        required: tuple[str, ...] = (),
        readonly: tuple[str, ...] = (),
        validate=None,
        combo_options: dict[str, list[str]] | None = None,
        size: str = "460x320",
    ):
        super().__init__(master)
        self.title(title)
        self.geometry(size)
        self.resizable(False, False)
        self.configure(fg_color=BG)
        self.on_submit = on_submit
        self.required = required
        self.validate = validate
        self.labels = {key: label for key, label, _, _ in fields}
        self.entries: dict = {}

        # 内容区可滚动，保存按钮固定在底部：字段多时也不会被挤出窗口
        self.grid_rowconfigure(0, weight=1)
        self.grid_columnconfigure(0, weight=1)
        body = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        body.grid(row=0, column=0, sticky="nsew", padx=(8, 2), pady=(2, 0))
        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.grid(row=1, column=0, sticky="ew", padx=18, pady=(6, 12))

        combo_options = combo_options or {}
        first = None
        for i, (key, label, value, kind) in enumerate(fields):
            if kind == "check":
                entry = ctk.CTkCheckBox(
                    body, text=label, text_color=TEXT, font=ctk.CTkFont(size=12),
                    border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
                    checkmark_color=ON_ACCENT,
                )
                entry.pack(fill="x", padx=10, pady=(14 if i == 0 else 10, 0))
                if value:
                    entry.select()
                self.entries[key] = entry
                if first is None and key not in readonly:
                    first = entry
                continue
            ctk.CTkLabel(
                body, text=label, anchor="w", text_color=MUTED,
                font=ctk.CTkFont(size=12),
            ).pack(fill="x", padx=10, pady=(14 if i == 0 else 10, 0))
            if kind in ("combo", "combo_edit"):
                entry = ctk.CTkComboBox(
                    body, values=combo_options.get(key, []),
                    state="readonly" if kind == "combo" else "normal",
                    fg_color=CARD, border_color=BORDER, text_color=TEXT,
                    button_color=CARD_HOVER, button_hover_color=BORDER,
                    dropdown_fg_color=CARD, dropdown_hover_color=CARD_HOVER,
                    dropdown_text_color=TEXT,
                )
                entry.pack(fill="x", padx=10)
                entry.set(value)
            elif kind == "multiline":
                entry = ctk.CTkTextbox(
                    body, height=90, fg_color=CARD, border_width=1,
                    border_color=BORDER, text_color=TEXT, wrap="word",
                )
                entry.pack(fill="x", padx=10)
                if value:
                    entry.insert("1.0", value)
            else:
                entry = ctk.CTkEntry(
                    body, show="●" if kind == "password" else "",
                    fg_color=CARD, border_color=BORDER, text_color=TEXT,
                    placeholder_text_color=MUTED,
                )
                entry.pack(fill="x", padx=10)
                if value:
                    entry.insert(0, value)
            if key in readonly:
                entry.configure(state="disabled")
            self.entries[key] = entry
            if kind in ("dir", "file"):
                ctk.CTkButton(
                    body,
                    text="  浏览目录…" if kind == "dir" else "  浏览…",
                    image=icon("folder-open", MUTED, 13), compound="left",
                    height=28, corner_radius=8, fg_color="transparent",
                    border_width=1, border_color=BORDER, text_color=MUTED,
                    hover_color=CARD_HOVER,
                    command=lambda e=entry, k=kind: self._browse(e, k),
                ).pack(fill="x", padx=10, pady=(6, 0))
            if first is None and key not in readonly:
                first = entry

        ctk.CTkButton(
            footer, text="保存", width=100, height=32, corner_radius=8,
            fg_color=ACCENT, hover_color=ACCENT_HOVER, text_color=ON_ACCENT,
            font=ctk.CTkFont(size=12, weight="bold"), command=self._submit,
        ).pack()
        (first or self).focus_set()
        _make_modal(self)

    def _browse(self, entry: ctk.CTkEntry, kind: str) -> None:
        if kind == "dir":
            picked = filedialog.askdirectory(parent=self, title="选择目录")
        else:
            filetypes = (
                [("程序", "*.exe"), ("快捷方式", "*.lnk"), ("全部文件", "*.*")]
                if os.name == "nt"
                else [("全部文件", "*.*")]
            )
            picked = filedialog.askopenfilename(
                parent=self, title="选择程序", filetypes=filetypes,
            )
        if picked:
            entry.delete(0, "end")
            entry.insert(0, os.path.normpath(picked))

    def _warn(self, msg: str) -> None:
        show_warning(self, msg)

    def _submit(self) -> None:
        def value_of(e):
            if isinstance(e, ctk.CTkCheckBox):
                return bool(e.get())
            if isinstance(e, ctk.CTkTextbox):
                return e.get("1.0", "end-1c").strip()
            return e.get().strip()

        values = {key: value_of(e) for key, e in self.entries.items()}
        missing = [self.labels[k].split("（")[0] for k in self.required if not values[k]]
        if missing:
            self._warn(f"{'、'.join(missing)}不能为空")
            return
        error = self.validate(values) if self.validate else None
        if error:
            self._warn(error)
            return
        self.on_submit(values)
        self.destroy()
