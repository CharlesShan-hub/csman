"""设置 · 行内操作页：选择资源行尾显示哪些动作，并调整它们的先后顺序。"""

from __future__ import annotations

import customtkinter as ctk

from ....row_actions import GROUPS, inline_actions, ordered_actions
from ...icons import icon
from ...message import ask_yes_no
from ...theme import (
    ACCENT,
    ACCENT_HOVER,
    BORDER,
    CARD,
    CARD_HOVER,
    DANGER,
    MUTED,
    ON_ACCENT,
    SELECTED,
    TEXT,
)


class RowActionsPageMixin:
    def _build_row_actions_page(self, page: ctk.CTkFrame) -> None:
        head = ctk.CTkFrame(page, fg_color="transparent")
        head.pack(fill="x", padx=4)
        ctk.CTkLabel(
            head, text="行内操作",
            font=ctk.CTkFont(size=15, weight="bold"), text_color=TEXT, anchor="w",
        ).pack(side="left")
        ctk.CTkButton(
            head, text="恢复默认", width=76, height=26, corner_radius=7,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=MUTED, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=11),
            command=self._reset_row_actions,
        ).pack(side="right")
        ctk.CTkLabel(
            page,
            text="勾选 = 直接显示在行尾；不勾 = 收进「…」菜单。用箭头调整先后顺序，改动立即生效",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        self._row_actions_body = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self._row_actions_body.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_row_actions_list()

    def _render_row_actions_list(self) -> None:
        body = self._row_actions_body
        for w in body.winfo_children():
            w.destroy()
        self._row_action_vars: dict[str, ctk.BooleanVar] = {}
        self._row_action_states: dict[str, ctk.CTkLabel] = {}

        for kind, title in GROUPS:
            ctk.CTkLabel(
                body, text=title, text_color=TEXT, anchor="w",
                font=ctk.CTkFont(size=12, weight="bold"),
            ).pack(fill="x", padx=2, pady=(8, 4))

            card = ctk.CTkFrame(
                body, fg_color=CARD, corner_radius=10,
                border_width=1, border_color=BORDER,
            )
            card.pack(fill="x")
            inline = inline_actions(self.config, kind)
            actions = ordered_actions(self.config, kind)
            for index, action in enumerate(actions):
                self._build_row_action_item(
                    card, kind, index, len(actions), action, action["id"] in inline
                )

    def _build_row_action_item(
        self, parent: ctk.CTkFrame, kind: str, index: int, total: int,
        action: dict, checked: bool,
    ) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", padx=12, pady=6)
        key = f"{kind}.{action['id']}"

        var = ctk.BooleanVar(value=checked)
        self._row_action_vars[key] = var
        color = DANGER if action.get("danger") else TEXT
        ctk.CTkCheckBox(
            row, width=22, text="", variable=var,
            checkbox_width=18, checkbox_height=18,
            border_color=BORDER, fg_color=ACCENT, hover_color=ACCENT_HOVER,
            checkmark_color=ON_ACCENT,
            command=lambda k=key, v=var: self._on_row_action_toggle(k, v),
        ).pack(side="left", padx=(0, 8))
        ctk.CTkLabel(
            row, text="", image=icon(action["icon"], color, 14),
        ).pack(side="left", padx=(0, 7))
        ctk.CTkLabel(
            row, text=action["label"], text_color=color, anchor="w",
            font=ctk.CTkFont(size=13),
        ).pack(side="left")

        # 右侧宽度固定；上 / 下各占一个固定槽位，缺箭头时也不会串列
        tools = ctk.CTkFrame(row, fg_color="transparent", width=52, height=24)
        tools.pack(side="right")
        tools.pack_propagate(False)
        for enabled, rotate, direction in (
            (index > 0, 180, "up"),
            (index < total - 1, 0, "down"),
        ):
            slot = ctk.CTkFrame(tools, fg_color="transparent", width=24, height=24)
            slot.pack(side="left", padx=(0, 4) if direction == "up" else 0)
            slot.pack_propagate(False)
            if enabled:
                self._arrow_button(
                    slot, rotate,
                    lambda k=key, d=direction: self._move_row_action(kind, k, d),
                ).pack()

        state = ctk.CTkLabel(
            row, text="", width=44, height=22, corner_radius=6,
            border_width=1, anchor="center", font=ctk.CTkFont(size=11),
        )
        self._style_row_action_state(state, checked)
        state.pack(side="right", padx=(0, 10))
        self._row_action_states[key] = state

    @staticmethod
    def _style_row_action_state(label: ctk.CTkLabel, on: bool) -> None:
        """行尾 = 强调色实底；收进菜单 = 描边弱化。"""
        label.configure(
            text="行尾" if on else "菜单",
            fg_color=SELECTED if on else "transparent",
            border_color=SELECTED if on else BORDER,
            text_color=ACCENT if on else MUTED,
        )

    def _arrow_button(self, parent, rotate: int, command) -> ctk.CTkButton:
        return ctk.CTkButton(
            parent, text="",
            image=icon("chevron-down", MUTED, 13, rotate=rotate),
            width=24, height=24, corner_radius=6, fg_color="transparent",
            hover_color=CARD_HOVER, command=command,
        )

    def _on_row_action_toggle(self, key: str, var: ctk.BooleanVar) -> None:
        on = bool(var.get())
        state = "on" if on else "off"

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                var.set(not on)
                return
            label = self._row_action_states.get(key)
            if label is not None:
                self._style_row_action_state(label, on)
            overrides = self.config.get("row_actions")
            if not isinstance(overrides, dict):
                overrides = {}
            overrides[key] = on
            self.config["row_actions"] = overrides
            if self.on_row_actions_change is not None:
                self.on_row_actions_change()

        if self.run_action is None:
            done(True, "")
            return
        self.run_action(
            "config", "row-action", key, state,
            ok_msg="行内操作已更新", on_done=done,
        )

    def _move_row_action(self, kind: str, key: str, direction: str) -> None:
        def done(ok: bool, _msg: str) -> None:
            if not ok:
                return
            order = [a["id"] for a in ordered_actions(self.config, kind)]
            action_id = key.split(".", 1)[1]
            index = order.index(action_id)
            target = index - 1 if direction == "up" else index + 1
            if 0 <= target < len(order):
                order[index], order[target] = order[target], order[index]
            orders = self.config.get("row_action_order")
            if not isinstance(orders, dict):
                orders = {}
            orders[kind] = order
            self.config["row_action_order"] = orders
            self._render_row_actions_list()
            if self.on_row_actions_change is not None:
                self.on_row_actions_change()

        if self.run_action is None:
            done(True, "")
            return
        self.run_action(
            "config", "row-action-move", key, direction,
            ok_msg="动作顺序已更新", on_done=done,
        )

    def _reset_row_actions(self) -> None:
        if not ask_yes_no(self, "恢复默认的行内操作？\n勾选和排序都会还原。"):
            return

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                return
            self.config.pop("row_actions", None)
            self.config.pop("row_action_order", None)
            self._render_row_actions_list()
            if self.on_row_actions_change is not None:
                self.on_row_actions_change()

        if self.run_action is None:
            done(True, "")
            return
        self.run_action(
            "config", "row-action-reset",
            ok_msg="已恢复默认行内操作", on_done=done,
        )
