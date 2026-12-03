"""csman GUI 的全部弹窗。

FormDialog 是通用表单基类：子类只需声明字段列表和提交回调，
输入框生成、必填校验、目录/文件浏览、置顶等样板都在基类处理。
"""

from __future__ import annotations

from .dialog_base import FormDialog, _ghost_button
from .dialog_forms import (
    BackupExportDialog,
    BackupRestoreDialog,
    ConnectionDialog,
    ConnectionPickerDialog,
    DatabaseDialog,
    EditorDialog,
    HealthDialog,
    OpenDialog,
    ProjectDialog,
    ScriptNoteDialog,
    SecretDialog,
    SiteDialog,
    TunnelDialog,
)
from .settings import SettingsDialog

__all__ = [
    "FormDialog",
    "ConnectionDialog",
    "BackupExportDialog",
    "BackupRestoreDialog",
    "HealthDialog",
    "ConnectionPickerDialog",
    "SiteDialog",
    "TunnelDialog",
    "SecretDialog",
    "ScriptNoteDialog",
    "DatabaseDialog",
    "OpenDialog",
    "ProjectDialog",
    "EditorDialog",
    "SettingsDialog",
    "_ghost_button",
]
