"""设置 · 分组页：调整项目分组在侧栏的显示顺序。"""

from __future__ import annotations

import customtkinter as ctk

from ...icons import icon
from ...theme import BORDER, CARD, MUTED, TEXT


class GroupsPageMixin:
    def _build_groups_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="分组",
            font=ctk.CTkFont(size=15, weight="bold"), text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page,
            text="调整分组在侧栏的先后顺序，「未分组」始终排在最后，改动立即生效",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        self._groups_body = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        self._groups_body.pack(fill="both", expand=True, padx=4, pady=(6, 0))
        self._render_groups_list()

    def _effective_groups(self) -> list[str]:
        """当前生效的分组顺序：配置里已登记的排前面，其余按打开设置时的展示顺序。"""
        configured = [
            str(g) for g in (self.config.get("groups") or [])
            if str(g).strip()
        ]
        display = list(self.groups_list)
        return [g for g in configured if g in display] + [
            g for g in display if g not in configured
        ]

    def _render_groups_list(self) -> None:
        body = self._groups_body
        for w in body.winfo_children():
            w.destroy()
        groups = self._effective_groups()
        if not groups:
            ctk.CTkLabel(
                body,
                text="还没有分组：在添加或编辑项目时填写「分组」即可创建",
                text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x", padx=2, pady=8)
            return
        card = ctk.CTkFrame(
            body, fg_color=CARD, corner_radius=10,
            border_width=1, border_color=BORDER,
        )
        card.pack(fill="x")
        for index, group in enumerate(groups):
            self._build_group_item(card, group, index, len(groups))

    def _build_group_item(
        self, parent: ctk.CTkFrame, group: str, index: int, total: int,
    ) -> None:
        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", padx=12, pady=6)
        ctk.CTkLabel(
            row, text="", image=icon("folder", MUTED, 14),
        ).pack(side="left", padx=(0, 8))
        ctk.CTkLabel(
            row, text=group, text_color=TEXT, anchor="w",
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
                    lambda g=group, d=direction: self._move_group(g, d),
                ).pack()

    def _move_group(self, group: str, direction: str) -> None:
        order = self._effective_groups()
        index = order.index(group)
        target = index - 1 if direction == "up" else index + 1
        if not (0 <= target < len(order)):
            return
        order[index], order[target] = order[target], order[index]

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                return
            self.config["groups"] = order
            self._render_groups_list()
            if self.on_groups_change is not None:
                self.on_groups_change()

        if self.run_action is None:
            done(True, "")
            return
        self.run_action(
            "config", "group-move", group, direction,
            ok_msg="分组顺序已更新", on_done=done,
        )
