"""设置 · 界面页：外观模式与主题选择。"""

from __future__ import annotations

import customtkinter as ctk

from ....themes import APPEARANCES, THEMES
from ...theme import (
    ACCENT,
    ACCENT_DEEP,
    BORDER,
    CARD,
    CARD_HOVER,
    MUTED,
    SELECTED,
    TEXT,
)


class AppearancePageMixin:
    def _build_appearance_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="界面", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="深色 / 浅色 / 跟随系统，切换后自动重启窗口生效",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)

        ctk.CTkLabel(
            page, text="外观模式", text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(fill="x", padx=4, pady=(12, 4))
        self._mode_labels = {label: key for key, label in APPEARANCES.items()}
        # 浅色主题文字是深色，选中块用浅底色才不会出现深字压深绿
        light = THEMES.get(self.theme, {}).get("mode") == "light"
        seg_selected = SELECTED if light else ACCENT_DEEP
        self._mode_switch = ctk.CTkSegmentedButton(
            page, values=list(APPEARANCES.values()), command=self._change_appearance,
            fg_color=CARD, selected_color=seg_selected, selected_hover_color=seg_selected,
            unselected_color=CARD, unselected_hover_color=CARD_HOVER,
            text_color=TEXT, font=ctk.CTkFont(size=12),
        )
        self._mode_switch.set(APPEARANCES[self.appearance])
        self._mode_switch.pack(fill="x", padx=4, pady=(0, 12))

        grid = ctk.CTkFrame(page, fg_color="transparent")
        grid.pack(fill="both", expand=True, padx=4)
        self._theme_cards: dict[str, ctk.CTkFrame] = {}
        for mode, title in (("dark", "深色主题"), ("light", "浅色主题")):
            ctk.CTkLabel(
                grid, text=title, text_color=MUTED, anchor="w",
                font=ctk.CTkFont(size=12, weight="bold"),
            ).pack(fill="x", padx=2, pady=(4, 6))
            row = ctk.CTkFrame(grid, fg_color="transparent")
            row.pack(fill="x")
            for col in range(2):
                row.grid_columnconfigure(col, weight=1)
            items = [(n, p) for n, p in THEMES.items() if p["mode"] == mode]
            for col, (name, palette) in enumerate(items):
                card = self._theme_card(row, name, palette)
                card.grid(
                    row=0, column=col, sticky="ew",
                    padx=(0, 6) if col == 0 else (6, 0),
                )
                self._theme_cards[name] = card
            ctk.CTkFrame(grid, height=6, fg_color="transparent").pack(fill="x")

    def _theme_card(self, parent, name: str, palette: dict) -> ctk.CTkFrame:
        card = ctk.CTkFrame(
            parent, fg_color=CARD, corner_radius=10, border_width=2,
            border_color=ACCENT if name == self.theme else BORDER,
        )
        preview = ctk.CTkFrame(card, fg_color=palette["bg"], corner_radius=8, height=46)
        preview.pack(fill="x", padx=10, pady=(10, 6))
        preview.pack_propagate(False)
        ctk.CTkFrame(
            preview, fg_color=palette["sidebar"], width=40, corner_radius=5,
        ).pack(side="left", fill="y", padx=(6, 4), pady=6)
        panel = ctk.CTkFrame(preview, fg_color=palette["card"], corner_radius=5)
        panel.pack(side="left", fill="both", expand=True, padx=(0, 6), pady=6)
        ctk.CTkLabel(
            panel, text="Aa", text_color=palette["text"],
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(side="left", padx=8)
        ctk.CTkFrame(
            panel, fg_color=palette["accent"], width=22, height=8, corner_radius=4,
        ).pack(side="right", padx=8)

        foot = ctk.CTkFrame(card, fg_color="transparent")
        foot.pack(fill="x", padx=10, pady=(0, 10))
        ctk.CTkLabel(
            foot, text=name, text_color=TEXT, anchor="w",
            font=ctk.CTkFont(size=12, weight="bold"),
        ).pack(side="left")
        if name == self.theme:
            ctk.CTkLabel(
                foot, text="当前", text_color=ACCENT, font=ctk.CTkFont(size=11),
            ).pack(side="right")

        def bind(widget) -> None:
            widget.bind("<Button-1>", lambda _e, n=name: self._pick_theme(n))
            widget.configure(cursor="hand2")
            for child in widget.winfo_children():
                bind(child)

        bind(card)
        return card

    def _change_appearance(self, label: str) -> None:
        key = self._mode_labels.get(label)
        if key is None or key == self.appearance:
            return
        self.appearance = key
        self._save_appearance(key, None)

    def _pick_theme(self, name: str) -> None:
        palette = THEMES.get(name)
        if palette is None:
            return
        mode = palette["mode"]
        if name == self.theme and mode == self.appearance:
            return
        self.theme, self.appearance = name, mode
        self._save_appearance(mode, name)

    def _save_appearance(self, mode: str, theme: str | None) -> None:
        if self.run_action is None or self._applying_theme:
            return
        self._applying_theme = True
        args = ["config", "appearance", mode]
        if theme:
            args.append(theme)

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                self._applying_theme = False
                return
            if self.on_theme_change is not None:
                self.on_theme_change()

        self.run_action(*args, ok_msg="外观已保存，正在重启…", on_done=done)
