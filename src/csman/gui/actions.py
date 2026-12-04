"""主窗口卡片动作与弹窗（全部走 csman 命令）。"""

from __future__ import annotations

import threading

import customtkinter as ctk

from ..backend import cs_run as _cs, load_connections_json, load_editors_json
from .dialogs import (
    ConnectionDialog,
    ConnectionPickerDialog,
    DatabaseDialog,
    OpenDialog,
    ScriptNoteDialog,
    SecretDialog,
    SiteDialog,
    TunnelDialog,
)
from .message import ask_yes_no


class ActionsMixin:
    """卡片动作、增删改弹窗与命令调用。"""

    # ---------- 动作（全部走 csman 命令） ----------

    def _do_action(
        self, *args: str, ok_msg: str, reload_on_success: bool = False,
        on_done=None, env: dict[str, str] | None = None,
    ) -> None:
        """后台线程执行一条 csman 动作命令，期间界面保持响应。

        env 用于传口令等敏感参数，避免出现在命令行里。
        完成后回主线程：状态栏显示结果，on_done(ok, msg) 可选回调，
        成功后可选自动刷新面板。
        """

        def worker():
            try:
                r = _cs(*args, env=env)
                ok = r.returncode == 0
                msg = ok_msg if ok else ((r.stderr or r.stdout).strip() or "命令执行失败")
            except FileNotFoundError as e:
                ok, msg = False, str(e)
            self.after(0, lambda: self._finish_action(ok, msg, reload_on_success, on_done))

        self._set_status(f"执行中：{args[0]}…")
        threading.Thread(target=worker, daemon=True).start()

    def _finish_action(self, ok: bool, msg: str, reload_on_success: bool, on_done) -> None:
        self._set_status(msg, error=not ok)
        if on_done is not None:
            on_done(ok, msg)
        if ok and reload_on_success:
            self.reload_projects()

    def _confirm_remove(self, prompt: str, *args: str, ok_msg: str) -> None:
        """确认后执行移出类命令并刷新（移出连接 / 链接 / 密钥 / 打开方式 / 项目共用）。"""
        if not ask_yes_no(self, prompt, danger=True):
            return
        self._do_action(*args, ok_msg=ok_msg, reload_on_success=True)

    def run_script(self, script_name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "run", self.selected_name, script_name,
            ok_msg=f"已在新窗口运行：{self.selected_name} · {script_name}",
        )

    def set_script_hidden(self, script_name: str, hidden: bool) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "script-hide" if hidden else "script-show",
            self.selected_name, script_name,
            ok_msg=(
                f"已隐藏脚本：{script_name}（右键可取消隐藏）"
                if hidden else f"已取消隐藏：{script_name}"
            ),
            reload_on_success=True,
        )

    def set_script_note(self, script_name: str, note: str) -> None:
        if self.selected_name is None:
            return
        project_name = self.selected_name
        args = ["script-note", project_name, script_name]
        if note.strip():
            args += ["--text", note]
            ok_msg = f"已保存备注：{script_name}"
        else:
            args += ["--clear"]
            ok_msg = f"已清除备注：{script_name}"

        def apply(ok: bool, _msg: str) -> None:
            # 备注只影响悬浮提示，就地改内存即可；全量重载会让整个界面闪一下
            if not ok:
                return
            project = next(
                (p for p in self.projects if p["name"] == project_name), None
            )
            if project is None:
                return
            for script in project.get("scripts", []):
                if script["name"] == script_name:
                    script["description"] = note.strip()
                    break

        self._do_action(*args, ok_msg=ok_msg, on_done=apply)

    def edit_script_note(self, script: dict) -> None:
        if self.selected_name is None:
            return
        ScriptNoteDialog(
            self, f"脚本备注 · {script['name']}",
            lambda note: self.set_script_note(script["name"], note),
            note=script.get("description") or "",
        )

    def open_editor(self) -> None:
        if self.selected_name is None:
            return
        self._do_action("open", self.selected_name, ok_msg=f"已在编辑器打开：{self.selected_name}")

    def open_folder(self) -> None:
        if self.selected_name is None:
            return
        self._do_action("open", self.selected_name, "--folder", ok_msg=f"已打开目录：{self.selected_name}")

    def connect_ssh(self, conn_name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "ssh", self.selected_name, "--conn", conn_name,
            ok_msg=f"已在新窗口发起连接：{conn_name}",
        )

    def copy_conn_password(self, name: str) -> None:
        self._do_action(
            "connection-copy-password", name, ok_msg=f"密码已复制到剪贴板（{name}）"
        )

    def remove_conn(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定从项目移出连接「{name}」？\n不会删除全局连接",
            "project-connection-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出连接：{name}",
        )

    def open_add_conn_dialog(self) -> None:
        if self.selected_name is None:
            return
        try:
            available = load_connections_json()
        except Exception as e:
            self._set_status(f"读取全局连接失败：{e}", error=True)
            return
        project = next((p for p in self.projects if p["name"] == self.selected_name), None)
        attached = {c["name"].lower() for c in (project["connections"] if project else [])}
        options = [c for c in available if c["name"].lower() not in attached]

        def pick(name: str) -> None:
            self._do_action(
                "project-connection-add", self.selected_name, name,
                ok_msg=f"已引用连接：{name}", reload_on_success=True,
            )

        def create() -> None:
            def submit(
                name: str, user: str, address: str, password: str, _clear: bool
            ) -> None:
                # --password 必须显式传（空串=不存密码），否则子进程会卡在隐藏输入上
                def attach(ok: bool, _msg: str) -> None:
                    if ok:
                        pick(name)

                self._do_action(
                    "connection-add", name, user, address, "--password", password,
                    ok_msg=f"已添加连接：{name}", on_done=attach,
                )

            ConnectionDialog(self, "添加全局连接", submit)

        ConnectionPickerDialog(self, options, pick, on_create=create)

    # ---------- 链接（全部走 csman 命令） ----------

    def open_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action("site", self.selected_name, name, ok_msg=f"已在浏览器打开：{name}")

    def remove_site(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出链接「{name}」？",
            "site-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出链接：{name}",
        )

    def open_add_site_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            self._do_action(
                "site-add", self.selected_name, name, url, "--desc", desc,
                ok_msg=f"已添加链接：{name}", reload_on_success=True,
            )

        SiteDialog(self, f"添加链接 · {self.selected_name}", submit)

    def edit_site(self, s: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, url: str, desc: str) -> None:
            # 链接名不可改（name 置灰），只传 --url / --desc（空串=清除描述）
            self._do_action(
                "site-edit", self.selected_name, name, "--url", url, "--desc", desc,
                ok_msg=f"已更新链接：{name}", reload_on_success=True,
            )

        SiteDialog(
            self, f"修改链接 · {s['name']}", submit,
            name=s["name"], url=s["url"], desc=s["description"],
        )

    # ---------- 隧道（全部走 csman 命令） ----------

    def start_tunnel(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "tunnel-start", self.selected_name, name,
            ok_msg=f"已在新窗口启动隧道：{name}",
        )

    def remove_tunnel(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出隧道「{name}」？",
            "tunnel-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出隧道：{name}",
        )

    def open_add_tunnel_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, config: str) -> None:
            self._do_action(
                "tunnel-add", self.selected_name, name, "--config", config,
                ok_msg=f"已添加隧道：{name}", reload_on_success=True,
            )

        TunnelDialog(self, f"添加隧道 · {self.selected_name}", submit)

    # ---------- 数据库备忘（全部走 csman 命令） ----------

    def copy_db_address(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "db-copy-address", self.selected_name, name,
            ok_msg=f"数据库地址已复制（{name}）",
        )

    def copy_db_password(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "db-copy-password", self.selected_name, name,
            ok_msg=f"数据库密码已复制（{name}）",
        )

    def remove_db(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出数据库备忘「{name}」？\n密码也会一起删除",
            "db-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出数据库备忘：{name}",
        )

    def open_add_db_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name, kind, host, port, database, username, note, password, _clear):
            args = [
                "db-add", self.selected_name, name,
                "--kind", kind, "--host", host, "--database", database,
                "--user", username, "--note", note, "--password", password,
            ]
            if port:
                args += ["--port", port]
            self._do_action(
                *args, ok_msg=f"已添加数据库备忘：{name}", reload_on_success=True,
            )

        DatabaseDialog(self, f"添加数据库备忘 · {self.selected_name}", submit)

    def edit_db(self, d: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name, kind, host, port, database, username, note, password, clear):
            # 名字不可改；port 传 0 = 清除；密码留空 = 不修改
            args = [
                "db-edit", self.selected_name, name,
                "--kind", kind, "--host", host, "--port", port or "0",
                "--database", database, "--user", username, "--note", note,
            ]
            if clear:
                args += ["--password", ""]
            elif password:
                args += ["--password", password]
            self._do_action(
                *args, ok_msg=f"已更新数据库备忘：{name}", reload_on_success=True,
            )

        DatabaseDialog(
            self, f"修改数据库备忘 · {d['name']}", submit,
            name=d["name"], kind=d["kind"], host=d["host"],
            port=str(d["port"] or ""), database=d["database"],
            username=d["username"], note=d["note"],
        )

    # ---------- 密钥（全部走 csman 命令） ----------

    def copy_secret(self, key: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "secret", "copy", self.selected_name, key,
            ok_msg=f"密码已复制（{key}）",
        )

    def remove_secret(self, key: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移除密钥「{key}」？\n密码也会一起删除",
            "secret", "remove", self.selected_name, key, "-y",
            ok_msg=f"已移除密钥：{key}",
        )

    def open_add_secret_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(key, desc, value, _clear):
            self._do_action(
                "secret", "add", self.selected_name, key,
                "--desc", desc, "--value", value,
                ok_msg=f"已添加密钥：{key}", reload_on_success=True,
            )

        SecretDialog(self, f"添加密钥 · {self.selected_name}", submit)

    def edit_secret(self, key: str, s: dict) -> None:
        if self.selected_name is None:
            return

        def submit(k, desc, value, clear):
            args = ["secret", "edit", self.selected_name, key, "--desc", desc]
            if clear:
                args.append("--clear")
            elif value:
                args += ["--value", value]
            self._do_action(
                *args, ok_msg=f"已更新密钥：{key}", reload_on_success=True,
            )

        SecretDialog(
            self, f"修改密钥 · {key}", submit,
            key=key, desc=s["description"],
        )

    # ---------- 打开方式（全部走 csman 命令） ----------

    def open_with(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._do_action(
            "open", self.selected_name, name, ok_msg=f"已用「{name}」方式打开：{self.selected_name}"
        )

    def _on_open_default_toggle(self, default_var: ctk.StringVar) -> None:
        if self.selected_name is None:
            return
        name = default_var.get()
        if name:
            args = ("open-default", self.selected_name, name)
            msg = f"项目默认打开方式：{name}"
        else:
            args = ("open-default", self.selected_name, "--clear")
            msg = "已清除项目默认打开方式"
        # 成功或失败都重新加载：成功时同步缓存，失败时把勾选状态弹回真实值
        self._do_action(
            *args, ok_msg=msg,
            reload_on_success=True,
            on_done=lambda ok, m: self.reload_projects() if not ok else None,
        )

    def remove_open(self, name: str) -> None:
        if self.selected_name is None:
            return
        self._confirm_remove(
            f"确定移出打开方式「{name}」？",
            "open-remove", self.selected_name, name, "-y",
            ok_msg=f"已移出打开方式：{name}",
        )

    def _editor_names(self) -> list[str]:
        """编辑器注册表里的名字（下拉列表用）；读取失败就给空列表。"""
        try:
            return [e["name"] for e in load_editors_json()]
        except Exception:
            return []

    def open_add_open_dialog(self) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, editor: str, directory: str) -> None:
            self._do_action(
                "open-add", self.selected_name, name, "--editor", editor, "--dir", directory,
                ok_msg=f"已添加打开方式：{name}", reload_on_success=True,
            )

        OpenDialog(
            self, f"添加打开方式 · {self.selected_name}", submit,
            editor_names=self._editor_names(),
        )

    def edit_open(self, t: dict) -> None:
        if self.selected_name is None:
            return

        def submit(name: str, editor: str, directory: str) -> None:
            # 打开方式名不可改（置灰）；空编辑器 = 清除（回全局默认）
            self._do_action(
                "open-edit", self.selected_name, name, "--editor", editor, "--dir", directory,
                ok_msg=f"已更新打开方式：{name}", reload_on_success=True,
            )

        OpenDialog(
            self, f"修改打开方式 · {t['name']}", submit,
            name=t["name"], editor=t["editor"], directory=t["dir"],
            editor_names=self._editor_names(),
        )
