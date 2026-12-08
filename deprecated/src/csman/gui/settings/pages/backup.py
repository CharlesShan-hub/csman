"""设置 · 备份与恢复页。"""

from __future__ import annotations

from pathlib import Path
from tkinter import filedialog

import customtkinter as ctk

from .... import backup as backup_mod
from ...dialog_forms import BackupExportDialog, BackupRestoreDialog
from ...message import ask_yes_no, show_error
from ...theme import BORDER, CARD_HOVER, MUTED, TEXT


class BackupPageMixin:
    def _build_backup_page(self, page: ctk.CTkFrame) -> None:
        ctk.CTkLabel(
            page, text="备份与恢复", font=ctk.CTkFont(size=15, weight="bold"),
            text_color=TEXT, anchor="w",
        ).pack(fill="x", padx=4)
        ctk.CTkLabel(
            page, text="导出 .csmanbak：AES-256 加密，含密码；口令忘了无法恢复",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4, pady=(0, 8))
        row = ctk.CTkFrame(page, fg_color="transparent")
        row.pack(fill="x", padx=4)
        ctk.CTkButton(
            row, text="导出加密备份", height=30, corner_radius=8,
            fg_color=CARD_HOVER, hover_color=BORDER, text_color=TEXT,
            font=ctk.CTkFont(size=12), command=self.export_backup,
        ).pack(side="left")
        ctk.CTkButton(
            row, text="从备份恢复", height=30, corner_radius=8,
            fg_color="transparent", border_width=1, border_color=BORDER,
            text_color=MUTED, hover_color=CARD_HOVER,
            font=ctk.CTkFont(size=12), command=self.import_backup,
        ).pack(side="left", padx=(8, 0))
        ctk.CTkLabel(
            page, text="恢复会先把当前配置留底到 ~/.csman/restore-bak-时间戳/",
            text_color=MUTED, font=ctk.CTkFont(size=11), anchor="w",
        ).pack(fill="x", padx=4, pady=(10, 0))

    def export_backup(self) -> None:
        path = filedialog.asksaveasfilename(
            parent=self, title="导出加密备份",
            defaultextension=".csmanbak",
            initialfile=backup_mod.default_name(),
            initialdir=str(Path.home()),
            filetypes=[("csman 备份", "*.csmanbak"), ("全部文件", "*.*")],
        )
        if not path:
            return

        def submit(password: str, hint: str) -> None:
            self.run_action(
                "backup", "-o", path, "--hint", hint,
                env={backup_mod.ENV_PASSWORD: password},
                ok_msg=f"已导出加密备份：{Path(path).name}",
            )

        BackupExportDialog(self, submit)

    def import_backup(self) -> None:
        path = filedialog.askopenfilename(
            parent=self, title="选择 csman 备份",
            filetypes=[("csman 备份", "*.csmanbak"), ("全部文件", "*.*")],
        )
        if not path:
            return
        try:
            info = backup_mod.read_info(path)
        except Exception as err:
            show_error(self, f"读取备份失败：{err}")
            return

        lines = [
            f"备份时间：{info['created_at'] or '未知'}",
            f"创建版本：csman {info['csman_version'] or '未知'}",
        ]
        if info["hint"]:
            lines.append(f"口令提示：{info['hint']}")
        if not ask_yes_no(
            self,
            "\n".join(lines) + "\n\n将覆盖当前配置并写回密码，继续？",
            danger=True,
        ):
            return

        def submit(password: str) -> None:
            def done(ok: bool, _msg: str) -> None:
                if ok and hasattr(self.master, "reload_projects"):
                    self.master.reload_projects()

            self.run_action(
                "restore", path, "-y",
                env={backup_mod.ENV_PASSWORD: password},
                ok_msg="恢复完成，已重新加载",
                on_done=done,
            )

        BackupRestoreDialog(self, submit)
