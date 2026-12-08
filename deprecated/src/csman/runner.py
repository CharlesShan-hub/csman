"""在新的终端窗口里执行命令 / 打开编辑器和目录 / 浏览器 / SSH 自动输密码。"""

from __future__ import annotations

import os
import re
import shlex
import shutil
import subprocess
import sys
import webbrowser
from pathlib import Path

from .config import CONFIG_DIR

IS_WINDOWS = os.name == "nt"
IS_MACOS = sys.platform == "darwin"

ASKPASS_FILE = CONFIG_DIR / ("askpass.bat" if IS_WINDOWS else "askpass.sh")
# WSL 里要用 POSIX 脚本；Windows 下额外生成一份，通过 /mnt/c/... 路径交给 WSL 里的 ssh
WSL_ASKPASS_FILE = CONFIG_DIR / "askpass-wsl.sh"

if IS_WINDOWS:
    # 支持的终端：wt（Windows Terminal + cmd）、PowerShell 7、PowerShell 5.1、经典 cmd、WSL
    TERMINALS = {
        "wt": "Windows Terminal",
        "pwsh": "PowerShell 7",
        "powershell": "Windows PowerShell",
        "cmd": "命令提示符",
        "wsl": "WSL",
    }
else:
    TERMINALS = {
        "auto": "自动选择",
        "gnome-terminal": "GNOME Terminal",
        "konsole": "Konsole",
        "xfce4-terminal": "Xfce Terminal",
        "x-terminal-emulator": "系统默认终端",
        "kitty": "kitty",
        "alacritty": "Alacritty",
        "xterm": "xterm",
    }

# Linux 下自动探测的顺序（优先桌面环境自带的，最后回退 xterm）
_LINUX_TERMINALS = [
    "gnome-terminal",
    "konsole",
    "xfce4-terminal",
    "x-terminal-emulator",
    "kitty",
    "alacritty",
    "xterm",
]


def _exe_stem(path: str) -> str:
    return Path(path).stem.lower()


def _terminal_kind(terminal: str) -> str:
    """把终端配置解析成类型：已知键原样返回，自定义路径按 exe 名识别。"""
    if terminal in TERMINALS:
        return terminal
    return {
        "pwsh": "pwsh",
        "powershell": "powershell",
        "wt": "wt",
        "wsl": "wsl",
        "cmd": "cmd",
    }.get(_exe_stem(terminal), "")


def terminal_from_config(cfg: dict) -> str:
    """从配置解析实际终端：`terminal` 是类型，`terminal_paths` 可覆盖成 exe 路径。"""
    terminal = str(cfg.get("terminal") or "wt")
    paths = cfg.get("terminal_paths") or {}
    if isinstance(paths, dict):
        custom = str(paths.get(terminal) or "")
        if custom:
            return custom
    return terminal


def terminal_argv(terminal: str, cwd: Path, command: str) -> list[str]:
    """按终端类型拼出启动参数。

    terminal 可以是内置类型名，也可以是终端 / shell 的可执行文件路径
    （例如 scoop 装的 pwsh.exe），按 exe 名匹配启动方式。
    Windows Terminal 不存在时回退经典 cmd。
    """
    if IS_WINDOWS:
        kind = _terminal_kind(terminal)
        custom = terminal if kind != terminal else None
        if kind == "wt":
            if custom or shutil.which("wt"):
                return [custom or "wt", "-d", str(cwd), "cmd", "/k", command]
        elif kind == "pwsh":
            # PowerShell 7（scoop / winget 安装）；没装就退回 Windows PowerShell 5.1
            if custom or shutil.which("pwsh"):
                return [custom or "pwsh", "-NoExit", "-Command", command]
            return ["powershell", "-NoExit", "-Command", command]
        elif kind == "powershell":
            return [custom or "powershell", "-NoExit", "-Command", command]
        elif kind == "wsl":
            if custom or shutil.which("wsl"):
                # 项目目录映射成 /mnt/d/...；命令跑完留一个交互式 bash（相当于 cmd /k）
                linux_cwd = _to_wsl_path(str(cwd)) or "/"
                return [
                    custom or "wsl", "--cd", linux_cwd,
                    "bash", "-lic", f"{command}; exec bash",
                ]
        elif kind == "cmd":
            return [custom or "cmd", "/k", command]
        if custom:
            raise ValueError(
                f"不认识的终端：{terminal}"
                "（支持 pwsh / powershell / wt / wsl / cmd 的可执行文件）"
            )
        return ["cmd", "/k", command]
    if IS_MACOS:
        raise ValueError("macOS 终端启动暂未支持，可以先用命令行手动运行")
    return _linux_terminal_argv(terminal, cwd, command)


def _pick_linux_terminal(preferred: str) -> str | None:
    if preferred and preferred != "auto" and shutil.which(preferred):
        return preferred
    for name in _LINUX_TERMINALS:
        if shutil.which(name):
            return name
    return None


def _linux_terminal_argv(terminal: str, cwd: Path, command: str) -> list[str]:
    """Linux 下用 bash 开新窗口；命令结束后保留窗口（相当于 cmd /k）。"""
    name = _pick_linux_terminal(terminal)
    if name is None:
        raise ValueError("没找到可用的终端模拟器，请安装 xterm 或设置 csman config terminal <终端名>")
    inner = f"cd {shlex.quote(str(cwd))} && {command}; exec bash"
    if name == "gnome-terminal":
        return [name, "--", "bash", "-lc", inner]
    if name == "xfce4-terminal":
        return [name, "-x", "bash", "-lc", inner]
    if name == "kitty":
        return [name, "bash", "-lc", inner]
    return [name, "-e", "bash", "-lc", inner]



def _powershell_compatible_env(env: dict) -> dict:
    """清理给 Windows PowerShell 5.1 的 PSModulePath。

    PowerShell 7 会把 PowerShell\\Modules、scoop 的 pwsh\\...\\Modules 一起带进子进程，
    5.1 先命中只兼容 Core 的 Microsoft.PowerShell.Utility 7.0，就找不到
    Import-PowerShellDataFile 这类命令，个人配置里的模块（如 Terminal-Icons）随之报错。
    """
    value = env.get("PSModulePath") or ""
    keep = []
    for part in value.split(os.pathsep):
        low = part.lower().replace("/", "\\").rstrip("\\")
        if not low:
            continue
        if "windowspowershell" in low:
            keep.append(part)  # 5.1 自己的模块目录
            continue
        if "\\pwsh\\" in low + "\\":
            continue
        if low.endswith("\\powershell\\modules") or "\\powershell\\7\\modules" in low:
            continue
        keep.append(part)
    env = dict(env)
    if keep:
        env["PSModulePath"] = os.pathsep.join(keep)
    else:
        env.pop("PSModulePath", None)  # 全被清掉就让 5.1 用自己的默认值
    return env


def _to_wsl_path(path: str) -> str | None:
    """Windows 路径转 WSL 的 /mnt/... 路径；不是盘符路径就返回 None。"""
    p = Path(path)
    if not p.drive or not p.is_absolute():
        return None
    drive = p.drive.rstrip(":").lower()
    rest = str(p)[len(p.drive):].replace("\\", "/")
    return f"/mnt/{drive}{rest}"


def _wsl_env(env: dict) -> dict:
    """把 ssh 自动输密码用的环境变量带进 WSL。

    WSL 不会自动继承 Windows 环境变量，要在 WSLENV 里点名；
    SSH_ASKPASS 也得换成 WSL 里能执行的 POSIX 脚本路径。
    """
    env = dict(env)
    if env.get("SSH_ASKPASS") and WSL_ASKPASS_FILE.exists():
        wsl_askpass = _to_wsl_path(str(WSL_ASKPASS_FILE))
        if wsl_askpass:
            env["SSH_ASKPASS"] = wsl_askpass
    names = [
        n for n in ("SSH_ASKPASS", "SSH_ASKPASS_REQUIRE", "DISPLAY", "CSMAN_SSH_PW")
        if n in env
    ]
    parts = [p for p in env.get("WSLENV", "").split(":") if p]
    have = {p.split("/")[0] for p in parts}
    parts.extend(n for n in names if n not in have)
    if parts:
        env["WSLENV"] = ":".join(parts)
    return env


def run_in_terminal(cwd: Path, command: str, terminal: str = "wt", extra_env: dict | None = None) -> None:
    """在新终端窗口执行 command（不阻塞、不捕获输出）。

    extra_env 会合并进子进程环境并一路继承到终端里的命令（SSH 自动输密码用）。
    """
    argv = terminal_argv(terminal, cwd, command)
    env = {**os.environ, **extra_env} if extra_env else os.environ
    if IS_WINDOWS and _exe_stem(argv[0]) == "powershell":
        env = _powershell_compatible_env(env)
    if IS_WINDOWS and _exe_stem(argv[0]) == "wsl":
        env = _wsl_env(env)
    if IS_WINDOWS:
        if _exe_stem(argv[0]) == "wt":
            subprocess.Popen(argv, env=env)
            return
        # 经典窗口需要自己的工作目录，并保持命令结束后窗口不关
        subprocess.Popen(
            argv,
            cwd=str(cwd),
            env=env,
            creationflags=subprocess.CREATE_NEW_CONSOLE,
        )
        return
    # Linux / macOS：新会话，关闭 csman 不会带走终端
    subprocess.Popen(argv, cwd=str(cwd), env=env, start_new_session=True)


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


def ssh_command(
    user: str, host: str, port: int | None = None, *, accept_new: bool = False
) -> str:
    """拼 ssh 命令。accept_new 用于自动输密码的场景。"""
    target = f"{user}@{host}" if user else host
    port_arg = f" -p {port}" if port else ""
    check = " -o StrictHostKeyChecking=accept-new" if accept_new else ""
    return f"ssh{check}{port_arg} {target}"


def ssh_askpass_env(password: str) -> dict | None:
    """构造让 ssh 自动输密码的环境变量；ssh 版本不支持时返回 None。

    密码只通过环境变量传递（不进命令行、不落盘）；
    辅助脚本从环境变量回显密码，避免密码里的 shell 特殊字符被当成命令执行。
    """
    if not _ssh_supports_askpass():
        return None
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    if IS_WINDOWS:
        if not ASKPASS_FILE.exists():
            # 文本模式写入，\n 会转成 CRLF（bat 需要）
            ASKPASS_FILE.write_text(
                "@echo off\nsetlocal enabledelayedexpansion\necho !CSMAN_SSH_PW!\n",
                encoding="ascii",
            )
        # WSL 里的 ssh 要用 POSIX 脚本，必须是 LF 换行，所以按 bytes 写
        WSL_ASKPASS_FILE.write_bytes(
            b'#!/bin/sh\nprintf \'%s\\n\' "$CSMAN_SSH_PW"\n'
        )
    else:
        ASKPASS_FILE.write_text(
            '#!/bin/sh\nprintf \'%s\\n\' "$CSMAN_SSH_PW"\n', encoding="utf-8"
        )
        ASKPASS_FILE.chmod(0o700)
    return {
        "SSH_ASKPASS": str(ASKPASS_FILE),
        "SSH_ASKPASS_REQUIRE": "force",
        "DISPLAY": os.environ.get("DISPLAY") or "localhost:0",
        "CSMAN_SSH_PW": password,
    }


# 配置的编辑器找不到时，按顺序探测的常见安装位置
if IS_WINDOWS:
    EDITOR_CANDIDATES = [
        r"%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe",
        r"%LOCALAPPDATA%\Programs\cursor\Cursor.exe",
        r"%LOCALAPPDATA%\Programs\Sublime Text\sublime_text.exe",
        r"%ProgramFiles%\Notepad++\notepad++.exe",
    ]
elif IS_MACOS:
    EDITOR_CANDIDATES = [
        "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code",
        "/Applications/Cursor.app/Contents/Resources/app/bin/cursor",
        "/Applications/Sublime Text.app/Contents/SharedSupport/bin/subl",
    ]
else:
    EDITOR_CANDIDATES = [
        "/usr/bin/code",
        "/usr/bin/cursor",
        "/usr/bin/subl",
        "/snap/bin/code",
    ]


def resolve_lnk(lnk: Path) -> str | None:
    """解析 Windows 快捷方式（.lnk）的目标路径，失败返回 None。"""
    if not IS_WINDOWS:
        return None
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
    if IS_WINDOWS:
        subprocess.Popen(["explorer", str(path)])
    elif IS_MACOS:
        subprocess.Popen(["open", str(path)])
    else:
        subprocess.Popen(["xdg-open", str(path)])


def open_url(url: str) -> None:
    """用系统默认浏览器打开网址（缺协议时补 http://）。"""
    if "://" not in url:
        url = "http://" + url
    webbrowser.open(url)
