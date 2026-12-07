"""通用表单弹窗基类与辅助函数。

FormDialog 是通用表单基类：子类只需声明字段列表和提交回调，
输入框生成、必填校验、目录/文件浏览、置顶等样板都在基类处理。
"""

from __future__ import annotations

import os
from tkinter import colorchooser, filedialog

import customtkinter as ctk

from ..assets import list_project_icons
from .icons import AVATAR_PALETTES, avatar, avatar_color, icon, normalize_color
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
    ico = getattr(dialog.master, "_logo_ico", None) or getattr(
        getattr(dialog.master, "master", None), "_logo_ico", None
    )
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
        color    头像底色：色板预览 + 「选择颜色…」，值为 #RRGGBB 或空（自动）
        icon     图标选择：头像预览 + 「选择图标…」，值为 assets/icons 里的名字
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
        note: str = "",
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
        # 颜色和图标互相关联：改颜色时刷新图标预览
        self._color_var = None
        self._icon_refresh = None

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

        if note:
            ctk.CTkLabel(
                body, text=note, text_color=MUTED, font=ctk.CTkFont(size=12),
                anchor="w", justify="left", wraplength=380,
            ).pack(fill="x", padx=10, pady=(10, 0))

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
            if kind == "color":
                entry, pick_btn = self._color_field(body, str(value or ""))
                self.entries[key] = entry
                if first is None and key not in readonly:
                    first = pick_btn
                continue
            if kind == "icon":
                entry, pick_btn = self._icon_field(body, str(value or ""))
                self.entries[key] = entry
                if first is None and key not in readonly:
                    first = pick_btn
                continue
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

    def _sample_name(self) -> str:
        """取当前项目名给自动配色 / 预览用；没有就退回 A。"""
        entry = self.entries.get("name")
        try:
            return str(entry.get()).strip() or "A"
        except Exception:
            return "A"

    def _color_field(self, parent, current: str):
        """头像颜色行：色块预览 + 当前值 + 选择按钮。"""
        var = ctk.StringVar(value=current)
        self._color_var = var
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", padx=10, pady=(6, 0))
        swatch = ctk.CTkLabel(row, width=30, height=30, text="", corner_radius=8)
        swatch.pack(side="left")
        name_lb = ctk.CTkLabel(
            row, text="", text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        )
        name_lb.pack(side="left", padx=(8, 0), fill="x", expand=True)

        def refresh() -> None:
            color = var.get().strip()
            swatch.configure(fg_color=normalize_color(color) or avatar_color(self._sample_name()))
            name_lb.configure(text=color.upper() if color else "自动（按项目名）")
            if self._icon_refresh is not None:
                self._icon_refresh()

        def pick() -> None:
            ColorPickerDialog(
                self, var.get(),
                lambda color: (var.set(color), refresh()),
                self._sample_name(),
            )

        refresh()
        pick_btn = ctk.CTkButton(
            row, text="选择颜色…", width=96, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=pick,
        )
        pick_btn.pack(side="right")
        return var, pick_btn

    def _icon_field(self, parent, current: str):
        """图标选择行：头像预览 + 当前名字 + 选择按钮。"""
        var = ctk.StringVar(value=current)
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", padx=10, pady=(6, 0))
        preview = ctk.CTkLabel(row, text="", width=30, height=30)
        preview.pack(side="left")
        name_lb = ctk.CTkLabel(
            row, text="", text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w"
        )
        name_lb.pack(side="left", padx=(8, 0), fill="x", expand=True)

        def refresh() -> None:
            name = var.get().strip()
            color = self._color_var.get().strip() if self._color_var else ""
            preview.configure(image=avatar("A", name, 28, color=color))
            name_lb.configure(text=name or "默认（彩色首字母）")

        self._icon_refresh = refresh

        def pick() -> None:
            IconPickerDialog(self, var.get(), lambda name: (var.set(name), refresh()))

        refresh()
        pick_btn = ctk.CTkButton(
            row, text="选择图标…", width=96, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=pick,
        )
        pick_btn.pack(side="right")
        return var, pick_btn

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


class IconPickerDialog(ctk.CTkToplevel):
    """项目图标选择器：默认头像 + 一格格 Lucide 图标。"""

    def __init__(self, master, current: str, on_pick):
        super().__init__(master)
        self._parent = master
        self._on_pick = on_pick
        self.title("选择项目图标")
        self.geometry("600x540")
        self.resizable(False, False)
        self.configure(fg_color=BG)
        self.protocol("WM_DELETE_WINDOW", self._close)
        self.bind("<Escape>", lambda _e: self._close())

        ctk.CTkLabel(
            self, text="选择图标", anchor="w", text_color=TEXT,
            font=ctk.CTkFont(size=15, weight="bold"),
        ).pack(fill="x", padx=18, pady=(14, 2))
        ctk.CTkLabel(
            self, text="不选图标 = 默认的彩色首字母头像", anchor="w",
            text_color=MUTED, font=ctk.CTkFont(size=11),
        ).pack(fill="x", padx=18)

        grid = ctk.CTkScrollableFrame(
            self, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        grid.pack(fill="both", expand=True, padx=10, pady=(8, 0))

        names = ["", *list_project_icons()]
        columns = 6
        for i, name in enumerate(names):
            active = name == current
            cell = ctk.CTkButton(
                grid,
                text="默认" if not name else name,
                image=avatar("A", name, 22),
                compound="top",
                width=86, height=70, corner_radius=10,
                fg_color=CARD_HOVER if active else CARD,
                border_width=2 if active else 1,
                border_color=ACCENT if active else BORDER,
                text_color=TEXT if active else MUTED,
                hover_color=CARD_HOVER,
                font=ctk.CTkFont(size=9),
                command=lambda n=name: self._choose(n),
            )
            cell.grid(
                row=i // columns, column=i % columns,
                padx=4, pady=4, sticky="nsew",
            )
        for column in range(columns):
            grid.grid_columnconfigure(column, weight=1)

        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.pack(fill="x", padx=18, pady=(8, 12))
        ctk.CTkButton(
            footer, text="取消", width=80, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER, command=self._close,
        ).pack(side="right")

        _make_modal(self)

    def _choose(self, name: str) -> None:
        self._on_pick(name)
        self._close()

    def _close(self) -> None:
        try:
            self.grab_release()
        except Exception:
            pass
        self.destroy()
        # 把输入独占还给上一层表单
        try:
            self._parent.grab_set()
        except Exception:
            pass


class ColorPickerDialog(ctk.CTkToplevel):
    """头像颜色选择器：自动 / 莫兰迪 / 马卡龙 / 鲜明 / 自定义 RGB。"""

    def __init__(self, master, current: str, on_pick, sample_name: str = "A"):
        super().__init__(master)
        self._parent = master
        self._on_pick = on_pick
        self._current = (current or "").strip().upper()
        self._sample = sample_name
        self.title("选择头像颜色")
        self.geometry("520x430")
        self.resizable(False, False)
        self.configure(fg_color=BG)
        self.protocol("WM_DELETE_WINDOW", self._close)
        self.bind("<Escape>", lambda _e: self._close())

        ctk.CTkLabel(
            self, text="选择头像颜色", anchor="w", text_color=TEXT,
            font=ctk.CTkFont(size=15, weight="bold"),
        ).pack(fill="x", padx=18, pady=(14, 2))
        ctk.CTkLabel(
            self, text="浅色会自动配深色字形；不选则按项目名自动取色", anchor="w",
            text_color=MUTED, font=ctk.CTkFont(size=11),
        ).pack(fill="x", padx=18)

        auto_row = ctk.CTkFrame(self, fg_color="transparent")
        auto_row.pack(fill="x", padx=18, pady=(12, 0))
        ctk.CTkLabel(
            auto_row, text="自动", width=52, anchor="w", text_color=TEXT,
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(side="left")
        ctk.CTkButton(
            auto_row, text="按项目名自动取色", height=30, corner_radius=8,
            width=180,
            fg_color=avatar_color(self._sample),
            text_color="#ffffff",
            border_width=2 if not self._current else 1,
            border_color=ACCENT if not self._current else BORDER,
            hover_color=avatar_color(self._sample),
            font=ctk.CTkFont(size=12), command=lambda: self._choose(""),
        ).pack(side="left")

        for label, colors in AVATAR_PALETTES.items():
            row = ctk.CTkFrame(self, fg_color="transparent")
            row.pack(fill="x", padx=18, pady=(12, 0))
            ctk.CTkLabel(
                row, text=label, width=52, anchor="w", text_color=TEXT,
                font=ctk.CTkFont(size=12, weight="bold"),
            ).pack(side="left")
            for color in colors:
                active = color.upper() == normalize_color(self._current).upper()
                ctk.CTkButton(
                    row, text="", width=30, height=30, corner_radius=8,
                    fg_color=color, hover_color=color,
                    border_width=2 if active else 1,
                    border_color=ACCENT if active else BORDER,
                    command=lambda c=color: self._choose(c),
                ).pack(side="left", padx=3)

        custom_row = ctk.CTkFrame(self, fg_color="transparent")
        custom_row.pack(fill="x", padx=18, pady=(16, 0))
        ctk.CTkButton(
            custom_row, text="自定义 RGB…", width=120, height=30,
            corner_radius=8, fg_color="transparent", border_width=1,
            border_color=BORDER, text_color=TEXT, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self._custom,
        ).pack(side="left")
        ctk.CTkLabel(
            custom_row, text=self._current or "未设置", text_color=MUTED,
            font=ctk.CTkFont(size=11),
        ).pack(side="left", padx=(10, 0))

        footer = ctk.CTkFrame(self, fg_color="transparent")
        footer.pack(side="bottom", fill="x", padx=18, pady=12)
        ctk.CTkButton(
            footer, text="取消", width=80, height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=TEXT, hover_color=CARD_HOVER, command=self._close,
        ).pack(side="right")

        _make_modal(self)

    def _custom(self) -> None:
        initial = normalize_color(self._current) or avatar_color(self._sample)
        _rgb, hex_color = colorchooser.askcolor(
            color=initial, parent=self, title="自定义头像颜色"
        )
        try:
            self.grab_set()  # 原生取色器关掉后把独占拿回来
        except Exception:
            pass
        if hex_color:
            self._choose(hex_color.upper())

    def _choose(self, color: str) -> None:
        self._on_pick(color)
        self._close()

    def _close(self) -> None:
        try:
            self.grab_release()
        except Exception:
            pass
        self.destroy()
        try:
            self._parent.grab_set()
        except Exception:
            pass
