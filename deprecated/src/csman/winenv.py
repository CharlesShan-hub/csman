"""Windows 环境相关：用户级 PATH 增删、隐藏双击 exe 产生的控制台窗口。

PATH 只改 HKCU\\Environment 的 Path（免管理员），不动系统级 PATH；
增删用纯字符串函数实现，方便测试；注册表读写只做一层薄封装。
"""

from __future__ import annotations

import os

try:
    import winreg
except ImportError:  # 非 Windows 平台仅能使用纯字符串函数
    winreg = None  # type: ignore[assignment]

_ENV_KEY = "Environment"
_PATH_VALUE = "Path"


def _norm(entry: str) -> str:
    """比较用的规范形式：展开环境变量、去引号、统一大小写与分隔符。"""
    return os.path.normcase(os.path.normpath(os.path.expandvars(entry.strip().strip('"'))))


def path_entries(raw: str) -> list[str]:
    return [e for e in raw.split(";") if e.strip()]


def path_has_dir(raw: str, directory: str) -> bool:
    target = _norm(directory)
    return any(_norm(e) == target for e in path_entries(raw))


def path_add_dir(raw: str, directory: str) -> str:
    """把 directory 追加进 PATH 字符串；已在里面则原样返回。"""
    entries = path_entries(raw)
    if path_has_dir(raw, directory):
        return ";".join(entries)
    entries.append(directory)
    return ";".join(entries)


def path_remove_dir(raw: str, directory: str) -> str:
    """从 PATH 字符串里移除 directory（精确匹配）。"""
    target = _norm(directory)
    return ";".join(e for e in path_entries(raw) if _norm(e) != target)


def _require_windows() -> None:
    if winreg is None:
        raise RuntimeError("仅支持 Windows")


def _read_user_path() -> tuple[str, int]:
    _require_windows()
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, _ENV_KEY) as key:
            value, kind = winreg.QueryValueEx(key, _PATH_VALUE)
            return str(value), int(kind)
    except FileNotFoundError:
        return "", winreg.REG_EXPAND_SZ


def user_path() -> str:
    return _read_user_path()[0]


def is_in_user_path(directory: str) -> bool:
    return path_has_dir(user_path(), directory)


def _write_user_path(value: str, kind: int) -> None:
    with winreg.OpenKey(
        winreg.HKEY_CURRENT_USER, _ENV_KEY, 0, winreg.KEY_SET_VALUE
    ) as key:
        winreg.SetValueEx(key, _PATH_VALUE, 0, kind, value)


def add_to_user_path(directory: str) -> bool:
    """加入用户 PATH，返回是否发生了修改。"""
    raw, kind = _read_user_path()
    new = path_add_dir(raw, directory)
    if new == raw:
        return False
    _write_user_path(new, kind)
    return True


def remove_from_user_path(directory: str) -> bool:
    """从用户 PATH 移除，返回是否发生了修改。"""
    raw, kind = _read_user_path()
    new = path_remove_dir(raw, directory)
    if new == raw:
        return False
    _write_user_path(new, kind)
    return True


def broadcast_env_change() -> None:
    """广播环境变量变更，新开的资源管理器 / 终端才会读到新 PATH。"""
    if os.name != "nt":
        return
    try:
        import ctypes

        user32 = ctypes.WinDLL("user32", use_last_error=True)
        user32.SendMessageTimeoutW.argtypes = [
            ctypes.c_void_p, ctypes.c_uint, ctypes.c_size_t, ctypes.c_wchar_p,
            ctypes.c_uint, ctypes.c_uint, ctypes.POINTER(ctypes.c_size_t),
        ]
        result = ctypes.c_size_t()
        user32.SendMessageTimeoutW(
            0xFFFF, 0x001A, 0, "Environment", 0x0002, 5000, ctypes.byref(result)
        )
    except Exception:
        pass


def hide_own_console() -> None:
    """双击 exe 时隐藏附带的控制台窗口；从已有终端启动则不动。

    判断依据：当前控制台挂着的进程数。只有自己一个进程，说明是双击新开的
    控制台；从 cmd / PowerShell 里敲命令时，控制台里还有 shell，不能隐藏。
    """
    if os.name != "nt":
        return
    try:
        import ctypes

        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel32.GetConsoleWindow.restype = ctypes.c_void_p
        user32 = ctypes.WinDLL("user32", use_last_error=True)
        user32.ShowWindow.argtypes = [ctypes.c_void_p, ctypes.c_int]

        hwnd = kernel32.GetConsoleWindow()
        if not hwnd:
            return
        buf = (ctypes.c_uint * 4)()
        count = kernel32.GetConsoleProcessList(buf, len(buf))
        if count <= 1:
            user32.ShowWindow(hwnd, 0)  # SW_HIDE
    except Exception:
        pass
