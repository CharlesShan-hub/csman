"""csman GUI 主窗口（CustomTkinter）。

弹窗在 dialogs.py，子进程接口在 backend.py；本文件只负责主窗口的布局与动作。
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import threading
import tkinter as tk
from pathlib import Path

import customtkinter as ctk

from ..assets import build_ico, resolve_logo
from ..backend import (
    load_config_json,
    load_connections_json,
    load_editors_json,
    load_health_json,
    load_projects_json,
)
from ..config import load_config
from ..themes import THEMES, resolve_theme
from ..winenv import hide_own_console
from .actions import ActionsMixin
from .detail import DetailMixin
from .dialogs import HealthDialog, ProjectDialog, SettingsDialog
from .icons import dot, icon
from .message import show_info
from .sidebar import ProjectRow, SidebarMixin
from .theme import BG, DANGER, MUTED, SIDEBAR


class CsmanApp(SidebarMixin, DetailMixin, ActionsMixin, ctk.CTk):
    def __init__(self) -> None:
        super().__init__()
        self.title("csman")
        self.geometry("1060x720")
        self.minsize(820, 560)
        try:
            _theme = resolve_theme(load_config())[1]
        except Exception:
            _theme = "玄青"
        # “跟随系统”只在启动时解析一次，运行中不跟着系统切换，避免半深半浅
        ctk.set_appearance_mode(THEMES[_theme]["mode"])
        ctk.set_default_color_theme("blue")
        self.configure(fg_color=BG)

        self.projects: list[dict] = []
        self.selected_name: str | None = None
        self._load_seq = 0  # 后台加载序号：只应用最新一次的结果，防旧数据覆盖新数据
        self._search_after_id: str | None = None
        self._project_buttons: dict[str, ProjectRow] = {}
        self._detail_cache: dict[str, ctk.CTkFrame] = {}
        self._detail_sigs: dict[str, str] = {}
        self._detail_current: ctk.CTkFrame | None = None
        self._menu: tk.Toplevel | None = None  # 当前打开的右键 / 下拉菜单
        self._menus: list[tk.Toplevel] = []  # 菜单窗口（含二级菜单）
        self._submenu: tk.Toplevel | None = None
        self._submenu_for = None  # 二级菜单挂在哪个按钮上
        self._submenu_after: str | None = None

        self._build_statusbar()
        self._build_sidebar()
        self._build_detail()

        self._logo_ico: str | None = None
        self.apply_logo()

        self.reload_projects()

        # 主题切换重启后，自动回到「设置 → 界面」
        page = os.environ.pop("CSMAN_SETTINGS_PAGE", "")
        if page:
            self.after(600, lambda: self.open_settings(page))

    # ---------- 通用 ----------

    @staticmethod
    def _clear(frame: ctk.CTkFrame) -> None:
        for w in frame.winfo_children():
            w.destroy()

    @staticmethod
    def _signature(p: dict) -> str:
        return json.dumps(p, sort_keys=True, ensure_ascii=False)

    def _set_status(self, text: str, error: bool = False) -> None:
        color = DANGER if error else MUTED
        self.status_label.configure(text=text, text_color=color)
        self.status_dot.configure(image=dot(color, 8))

    def apply_logo(self, name: str | None = None) -> None:
        """应用窗口图标。

        必须走 iconbitmap（原生 .ico）：CustomTkinter 会在窗口创建 200ms 后
        用自带蓝色图标覆盖标题栏，只有调用过 iconbitmap 才会跳过这次覆盖。
        """
        try:
            if name is None:
                name = str(load_config_json().get("logo") or "")
            path = resolve_logo(name)
            if path is None:
                return
            ico = Path(tempfile.gettempdir()) / "csman-logo.ico"
            build_ico(ico, path.stem)
            self._logo_ico = str(ico)
            self.iconbitmap(self._logo_ico)  # 当前窗口，并阻止 CustomTkinter 覆盖
            self.iconbitmap(default=self._logo_ico)  # 之后新开的窗口
            for child in self.winfo_children():  # 已打开的弹窗也立即换掉
                if isinstance(child, tk.Toplevel):
                    try:
                        child.iconbitmap(self._logo_ico)
                    except Exception:
                        pass
            self.refresh_empty_logo(name)
        except Exception:
            pass  # 图标只是装饰，失败不影响使用

    def _restart(self) -> None:
        """保存外观后重启自身，让新配色对所有窗口生效。"""
        try:
            if getattr(sys, "frozen", False):
                cmd = [sys.executable, "gui"]
            else:
                cmd = [sys.executable, "-m", "csman", "gui"]
            env = dict(os.environ)
            env["CSMAN_SETTINGS_PAGE"] = "界面"
            subprocess.Popen(
                cmd, env=env,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                close_fds=True,
            )
        except Exception as e:
            self._set_status(f"重启失败：{e}，请手动重启 csman", error=True)
            return
        self.destroy()

    # ---------- 体检 ----------

    def check_health(self) -> None:
        self._set_status("体检中…")

        def worker():
            try:
                result, err = load_health_json(), None
            except Exception as e:
                result, err = None, e
            self.after(0, lambda: self._show_health(result, err))

        threading.Thread(target=worker, daemon=True).start()

    def _show_health(self, result, err) -> None:
        if err is not None:
            self._set_status(f"体检失败：{err}", error=True)
            return
        self._set_status(
            f"体检完成：{result['errors']} 个错误，{result['warnings']} 个提示"
        )
        if not result["items"]:
            show_info(
                self,
                f"检查了 {result['projects']} 个项目，没有发现失效项。",
                title="csman 体检",
            )
            return
        HealthDialog(self, result, on_locate=self._locate_project)

    def _locate_project(self, name: str) -> None:
        self.select_project(name)
        self._set_status(f"已定位项目：{name}")

    # ---------- 状态栏 ----------

    def _build_statusbar(self) -> None:
        bar = ctk.CTkFrame(self, height=28, corner_radius=0, fg_color=SIDEBAR)
        bar.pack(side="bottom", fill="x")
        # 右侧留给悬浮提示：鼠标停在脚本上时显示备注（没有备注则显示命令）
        self.hint_label = ctk.CTkLabel(
            bar, text="", text_color=MUTED, anchor="e", font=ctk.CTkFont(size=12)
        )
        self.hint_label.pack(side="right", padx=(4, 14), pady=4)
        self.status_dot = ctk.CTkLabel(
            bar, text="", image=dot(MUTED, 8)
        )
        self.status_dot.pack(side="left", padx=(14, 5), pady=4)
        self.status_label = ctk.CTkLabel(
            bar, text="就绪", text_color=MUTED, anchor="w", font=ctk.CTkFont(size=12)
        )
        self.status_label.pack(side="left", fill="x", expand=True, padx=(0, 4), pady=4)

    def set_hint(self, text: str) -> None:
        """底部状态栏右侧的悬浮提示；过长时截断。"""
        text = text.strip()
        if len(text) > 60:
            text = text[:59] + "…"
        self.hint_label.configure(text=text)

    def reload_projects(self) -> None:
        """后台重新加载数据（保留当前选中项），完成后回主线程渲染，不冻结界面。"""
        seq = self._load_seq + 1
        self._load_seq = seq

        def worker():
            try:
                data = load_projects_json()
                err = None
            except Exception as e:
                data, err = [], e
            self.after(0, lambda: self._apply_projects(seq, data, err))

        threading.Thread(target=worker, daemon=True).start()

    def _apply_projects(self, seq: int, data: list[dict], err) -> None:
        if seq != self._load_seq:  # 过期结果（中途又触发了一次加载），丢弃
            return
        if self._search_after_id is not None:
            self.after_cancel(self._search_after_id)
            self._search_after_id = None
        if err is not None:
            self.projects = []
            self.selected_name = None
        else:
            self.projects = data
            if self.selected_name is not None and not any(
                p["name"] == self.selected_name for p in self.projects
            ):
                self.selected_name = None

        self._prune_detail_cache()
        self._render_project_list()
        self._render_detail()
        if err is not None:
            self._set_status(f"加载失败：{err}", error=True)

    def _prune_detail_cache(self) -> None:
        """数据变了才销毁对应详情缓存，未变化的面板继续复用。"""
        signatures = {p["name"]: self._signature(p) for p in self.projects}
        for name in list(self._detail_cache):
            if signatures.get(name) == self._detail_sigs.get(name):
                continue
            frame = self._detail_cache.pop(name)
            self._detail_sigs.pop(name, None)
            if frame is self._detail_current:
                self._detail_current = None
            frame.destroy()

    # ---------- 设置 ----------

    def open_settings(self, page: str = "连接") -> None:
        try:
            conns = load_connections_json()
            eds = load_editors_json()
            cfg = load_config_json()
        except Exception as e:
            self._set_status(f"读取设置数据失败：{e}", error=True)
            return

        def run_action(
            *args: str, ok_msg: str = "设置已更新", on_done=None,
            env: dict[str, str] | None = None,
        ) -> None:
            self._do_action(*args, ok_msg=ok_msg, on_done=on_done, env=env)

        dialog = SettingsDialog(
            self, connections_list=conns, editors_list=eds,
            run_action=run_action, config=cfg, start_page=page,
            logo=str(cfg.get("logo") or ""), on_logo_change=self.apply_logo,
            on_theme_change=self._restart,
        )
        if page != "连接":
            # 重启后自动打开时，CustomTkinter 可能把窗口留在 withdrawn（启动早期
            # 处理标题栏颜色导致），这里再显式显示一次
            def _show() -> None:
                try:
                    dialog.deiconify()
                    dialog.lift()
                except Exception:
                    pass

            self.after(300, _show)

    # ---------- 项目管理（增删改） ----------

    def open_add_project_dialog(self) -> None:
        def submit(name: str, path: str, group: str, desc: str) -> None:
            def done(ok: bool, m: str) -> None:
                if ok:
                    self.selected_name = name
                    self.reload_projects()

            self._do_action(
                "project-add", name, path, "--group", group, "--desc", desc,
                ok_msg=f"已注册项目：{name}", on_done=done,
            )

        ProjectDialog(self, "添加项目", submit)

    def open_edit_project_dialog(self) -> None:
        p = self._selected_project()
        if p is None:
            return
        old_name = p["name"]

        def submit(name: str, path: str, group: str, desc: str) -> None:
            def done(ok: bool, m: str) -> None:
                if ok:
                    self.selected_name = name  # 可能改了名
                    self.reload_projects()

            self._do_action(
                "project-edit", old_name,
                "--name", name, "--path", path, "--group", group, "--desc", desc,
                ok_msg=f"已更新项目：{name}", on_done=done,
            )

        ProjectDialog(
            self, f"修改项目 · {old_name}", submit,
            name=old_name, path=p["path"], group=p["group"], desc=p["description"],
        )

    def remove_project_action(self) -> None:
        p = self._selected_project()
        if p is None:
            return
        self._confirm_remove(
            f"确定移出项目「{p['name']}」？\n\n不影响项目文件本身；\n凭据管理器里的密码不会删除（可用 csman secret delete 清理）",
            "project-remove", p["name"], "-y",
            ok_msg=f"已移出项目：{p['name']}",
        )


def launch() -> None:
    hide_own_console()  # 双击 exe 时不留下黑色控制台窗口
    CsmanApp().mainloop()
