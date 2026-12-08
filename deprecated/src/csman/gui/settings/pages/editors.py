"""设置 · 编辑器页：注册编辑器与全局默认编辑器。"""

from __future__ import annotations

import customtkinter as ctk

from ....backend import load_editors_json
from ...dialog_base import _ghost_button
from ...dialog_forms import EditorDialog
from ...icons import icon
from ...message import ask_yes_no, show_error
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


class EditorsPageMixin:
    def _build_editors_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="编辑器",
            font=ctk.CTkFont(size=15, weight="bold"), text_color=TEXT, anchor="w",
        ).pack(side="left")
        self._editor_count = ctk.CTkLabel(
            head, text="", text_color=MUTED, font=ctk.CTkFont(size=11),
        )
        self._editor_count.pack(side="left", padx=(6, 0))
        ctk.CTkButton(
            head, width=28, height=28, text="", image=icon("plus", MUTED, 15),
            fg_color="transparent", border_width=1, border_color=BORDER,
            hover_color=CARD_HOVER, command=self.add_editor,
        ).pack(side="right")
        ctk.CTkLabel(
            page, text="勾选即全局默认，csman open 与「编辑器打开」立即生效",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        # 所有勾选框共享一个变量，天然互斥：勾谁谁默认
        self._editor_default_var = ctk.StringVar(
            value=next((e["name"] for e in self.editors if e.get("is_default")), "")
        )

        self.editor_list_frame = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self.editor_list_frame.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_editors()

    def _render_editors(self) -> None:
        for w in self.editor_list_frame.winfo_children():
            w.destroy()
        self._editor_count.configure(text=str(len(self.editors)))
        if not self.editors:
            ctk.CTkLabel(
                self.editor_list_frame, text="还没有注册编辑器，点右上角的加号添加",
                text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=(4, 0))
            return
        for e in self.editors:
            row = ctk.CTkFrame(
                self.editor_list_frame, fg_color=CARD, corner_radius=10,
                border_width=1, border_color=BORDER,
            )
            row.pack(fill="x", pady=3)
            body = ctk.CTkFrame(row, fg_color="transparent")
            body.pack(fill="x", padx=12, pady=8)

            # 勾选 = 全局默认编辑器（互斥，勾完立即保存）
            ctk.CTkCheckBox(
                body, width=22, text="", variable=self._editor_default_var,
                onvalue=e["name"], offvalue="",
                checkbox_width=18, checkbox_height=18,
                border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
                checkmark_color=ON_ACCENT,
                command=self._on_editor_default_toggle,
            ).pack(side="left", padx=(0, 10))

            tools = ctk.CTkFrame(body, fg_color="transparent")
            tools.pack(side="right")
            _ghost_button(
                tools, "x", lambda ee=e: self.remove_editor(ee)
            ).pack(side="right")
            _ghost_button(
                tools, "pencil", lambda ee=e: self.edit_editor(ee)
            ).pack(side="right", padx=(0, 2))
            if e.get("is_default"):
                ctk.CTkLabel(
                    tools, text=" 默认 ", fg_color=SELECTED,
                    text_color=ACCENT, corner_radius=6,
                    font=ctk.CTkFont(size=11, weight="bold"),
                ).pack(side="right", padx=(0, 6))

            text = ctk.CTkFrame(body, fg_color="transparent")
            text.pack(side="left", fill="x", expand=True)
            ctk.CTkLabel(
                text, text=e["name"], text_color=TEXT,
                font=ctk.CTkFont(size=13, weight="bold"), anchor="w",
            ).pack(fill="x")
            path = e["path"] + (f"  ({e['args']})" if e.get("args") else "")
            ctk.CTkLabel(
                text, text=path, text_color=MUTED,
                font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", pady=(2, 0))

    def _refresh_editors(self) -> None:
        try:
            self.editors = load_editors_json()
        except Exception as err:
            show_error(self, f"刷新编辑器列表失败：{err}")
            return
        # 勾选状态跟随默认标记（比如默认编辑器被移出后勾选框清空）
        self._editor_default_var.set(
            next((e["name"] for e in self.editors if e.get("is_default")), "")
        )
        self._render_editors()

    def _on_editor_default_toggle(self) -> None:
        name = self._editor_default_var.get()
        if not name:
            # 全局默认必须有一个：取消勾选无效，勾选框弹回当前默认
            cur = next((e["name"] for e in self.editors if e.get("is_default")), "")
            if cur:
                self._editor_default_var.set(cur)
            return

        def done(ok: bool, msg: str) -> None:
            if ok:
                # 本地同步 is_default 标记，并重建列表让「默认」徽标跟着勾选走
                for e in self.editors:
                    e["is_default"] = e["name"].lower() == name.lower()
                self.after(10, self._render_editors)

        self.run_action("config", "editor", name, ok_msg=f"全局默认编辑器：{name}", on_done=done)

    def add_editor(self) -> None:
        def submit(name: str, path: str) -> None:
            self.run_action(
                "editor-add", name, path, ok_msg=f"已添加编辑器：{name}",
                on_done=lambda ok, msg: self._refresh_editors() if ok else None,
            )

        EditorDialog(self, "添加编辑器", submit)

    def edit_editor(self, e: dict) -> None:
        def submit(name: str, path: str) -> None:
            # 名字不可改（置灰），只传 --path（--args 不传，保留原参数）
            self.run_action(
                "editor-edit", e["name"], "--path", path, ok_msg=f"已更新编辑器：{e['name']}",
                on_done=lambda ok, msg: self._refresh_editors() if ok else None,
            )

        EditorDialog(self, f"修改编辑器 · {e['name']}", submit, name=e["name"], path=e["path"])

    def remove_editor(self, e: dict) -> None:
        if not ask_yes_no(self, f"确定移出编辑器「{e['name']}」？", danger=True):
            return
        self.run_action(
            "editor-remove", e["name"], "-y", ok_msg=f"已移出编辑器：{e['name']}",
            on_done=lambda ok, msg: self._refresh_editors() if ok else None,
        )
