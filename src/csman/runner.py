"""在新的终端窗口里执行命令 / 打开编辑器和目录 / 浏览器 / SSH 自动输密码。"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import webbrowser
from pathlib import Path

from .config import CONFIG_DIR

ASKPASS_BAT = CONFIG_DIR / "askpass.bat"

# 支持的终端：wt（Windows Terminal + cmd）、PowerShell、经典 cmd
TERMINALS = {
    "wt": "Windows Terminal",
    "powershell": "PowerShell",
    "cmd": "命令提示符",
}


def terminal_argv(terminal: str, cwd: Path, command: str) -> list[str]:
    """按终端类型拼出启动参数；Windows Terminal 不存在时回退经典 cmd。"""
    if terminal == "wt" and shutil.which("wt"):
        return ["wt", "-d", str(cwd), "cmd", "/k", command]
    if terminal == "powershell":
        return ["powershell", "-NoExit", "-Command", command]
    return ["cmd", "/k", command]


def run_in_terminal(cwd: Path, command: str, terminal: str = "wt", extra_env: dict | None = None) -> None:
    """在新终端窗口执行 command（不阻塞、不捕获输出）。

    extra_env 会合并进子进程环境并一路继承到终端里的命令（SSH 自动输密码用）。
    """
    env = {**os.environ, **extra_env} if extra_env else None
    argv = terminal_argv(terminal, cwd, command)
    if argv[0] == "wt":
        subprocess.Popen(argv, env=env)
        return
    # 经典窗口需要自己的工作目录，并保持命令结束后窗口不关
    subprocess.Popen(
        argv,
        cwd=str(cwd),
        env=env,
        creationflags=subprocess.CREATE_NEW_CONSOLE,
    )


def _ssh_supports_askpass() -> bool:
    """OpenSSH >= 8.4 才支持 SSH_ASKPASS_REQUIRE=force。"""
    try:
        r = subprocess.run(["ssh", "-V"], capture_output=True, text=True, errors="replace")
    except OSError:
        return False
    m = re.search(r"OpenSSH(?:_for_Windows)?[_-](\d+)\.(\d+)", r.stderr + r.stdout)
    if not m:
        return False
    return (int(m.group(1)), int(m.group(2))) >= (8, 4)


def ssh_askpass_env(password: str) -> dict | None:
    """构造让 ssh 自动输密码的环境变量；ssh 版本不支持时返回 None。

    密码只通过环境变量传递（不进命令行、不落盘）；
    askpass.bat 用延迟展开回显变量值，避免密码里的 cmd 特殊字符被当成命令执行。
    """
    if not _ssh_supports_askpass():
        return None
    if not ASKPASS_BAT.exists():
        CONFIG_DIR.mkdir(parents=True, exist_ok=True)
        # 文本模式写入，\n 会转成 CRLF（bat 需要）
        ASKPASS_BAT.write_text(
            "@echo off\nsetlocal enabledelayedexpansion\necho !CSMAN_SSH_PW!\n",
            encoding="ascii",
        )
    return {
        "SSH_ASKPASS": str(ASKPASS_BAT),
        "SSH_ASKPASS_REQUIRE": "force",
        "DISPLAY": "localhost:0",
        "CSMAN_SSH_PW": password,
    }


# 配置的编辑器找不到时，按顺序探测的常见安装位置
EDITOR_CANDIDATES = [
    r"%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe",
    r"%LOCALAPPDATA%\Programs\cursor\Cursor.exe",
    r"%LOCALAPPDATA%\Programs\Sublime Text\sublime_text.exe",
    r"C:\Program Files\Notepad++\notepad++.exe",
]


def resolve_lnk(lnk: Path) -> str | None:
    """解析 Windows 快捷方式（.lnk）的目标路径，失败返回 None。"""
    script = (
        "(New-Object -ComObject WScript.Shell)"
        f".CreateShortcut('{str(lnk).replace(chr(39), chr(39) * 2)}').TargetPath"
    )
    try:
        r = subprocess.run(
            ["powershell", "-NoProfile", "-Command", script],
            capture_output=True,
            text=True,
            errors="replace",
        )
    except OSError:
        return None
    return r.stdout.strip() or None


def resolve_editor(editor: str) -> tuple[str, str]:
    """把编辑器配置解析成 (可执行文件路径, 附加参数)。

    顺序：编辑器注册表（csman editor-add 注册的名字）→ PATH（shutil.which
    能找到 code.cmd 这类 shim）→ 直接给的 exe 路径 → 常见安装位置探测。
    找不到抛 ValueError。
    """
    from .editors import find_editor  # 延迟导入，避免与 editors.py 循环依赖

    if editor:
        reg = find_editor(editor)
        if reg is not None:
            if not Path(reg.path).is_file():
                raise ValueError(
                    f"编辑器「{editor}」的 exe 不存在：{reg.path}，修正：csman editor-edit {editor} --path <路径>"
                )
            return reg.path, reg.args
        found = shutil.which(editor)
        if found:
            return found, ""
        p = Path(editor).expanduser()
        if p.is_file():
            return str(p), ""
    for raw in EDITOR_CANDIDATES:
        p = Path(os.path.expandvars(raw))
        if p.is_file():
            return str(p), ""
    raise ValueError("找不到编辑器，请设置：csman editor-add <名字> <exe或lnk路径>")


def open_editor(path: Path, editor: str = "code") -> None:
    exe, args = resolve_editor(editor)
    extra = args.split() if args else []
    subprocess.Popen([exe, *extra, str(path)])


def open_folder(path: Path) -> None:
    subprocess.Popen(["explorer", str(path)])


def open_url(url: str) -> None:
    """用系统默认浏览器打开网址（缺协议时补 http://）。"""
    if "://" not in url:
        url = "http://" + url
    webbrowser.open(url)
