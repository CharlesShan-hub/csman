"""设置 · 图标页：选择应用图标。"""

from __future__ import annotations

import webbrowser

import customtkinter as ctk
from PIL import Image

from ....assets import list_logos, logo_dir
from ...icons import icon
from ...theme import ACCENT, BORDER, CARD, CARD_HOVER, ICON_URL, MUTED, TEXT


class LogoPageMixin:
    def _build_logo_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="应用图标", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="点一个就立即换上（保存在 ~/.csman/config.yaml）",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkButton(
            page, text="图标素材来自 iconfont「猫猫合集」",
            image=icon("arrow-up-right", MUTED, 11), compound="right",
            height=22, fg_color="transparent", hover_color=CARD_HOVER,
            text_color=MUTED, anchor="w", font=ctk.CTkFont(size=11),
            command=lambda: webbrowser.open(ICON_URL),
        ).pack(fill="x", padx=4, pady=(0, 6))

        grid = ctk.CTkScrollableFrame(
            page, fg_color="transparent",
            scrollbar_button_color=BORDER, scrollbar_button_hover_color=MUTED,
        )
        grid.pack(fill="both", expand=True, padx=4)
        names = list_logos()
        if not names:
            ctk.CTkLabel(
                grid, text="没有找到图标资源（assets/logos/png）",
                text_color=MUTED, font=ctk.CTkFont(size=12), anchor="w",
            ).pack(fill="x")
            return

        self._logo_images: list[ctk.CTkImage] = []
        self._logo_buttons: dict[str, ctk.CTkButton] = {}
        columns = 4
        for i, name in enumerate(names):
            try:
                with Image.open(logo_dir() / f"{name}.png") as im:
                    image = ctk.CTkImage(light_image=im.convert("RGBA"), size=(64, 64))
            except Exception:
                continue
            self._logo_images.append(image)  # 持有引用，防止被回收
            btn = ctk.CTkButton(
                grid, text=name, image=image, compound="top",
                width=112, height=112, corner_radius=10,
                fg_color=CARD, hover_color=CARD_HOVER, text_color=TEXT,
                border_width=2, border_color=ACCENT if name == self.logo else BORDER,
                font=ctk.CTkFont(size=12),
                command=lambda n=name: self._pick_logo(n),
            )
            btn.grid(row=i // columns, column=i % columns, padx=6, pady=6, sticky="nsew")
            self._logo_buttons[name] = btn
        for c in range(columns):
            grid.grid_columnconfigure(c, weight=1)

    def _pick_logo(self, name: str) -> None:
        if name == self.logo or self.run_action is None:
            return

        def done(ok: bool, _msg: str) -> None:
            if not ok:
                return
            self.logo = name
            self._mark_logo()
            if hasattr(self, "_about_banner"):
                self._about_banner.set_logo(name)
            if self.on_logo_change is not None:
                self.on_logo_change(name)

        self.run_action(
            "config", "logo", name, ok_msg=f"已应用图标：{name}", on_done=done,
        )

    def _mark_logo(self) -> None:
        for name, btn in self._logo_buttons.items():
            btn.configure(border_color=ACCENT if name == self.logo else BORDER)
