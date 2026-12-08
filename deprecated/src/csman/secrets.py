"""密码存取：系统凭据管理器（keyring）。

Windows 直接用 ctypes 调 CredReadW 判断密码是否存在（省掉 keyring ~70ms 导入）；
其它平台回退 keyring 查询。keyring / pyperclip 只在真正读写密码时才导入。
"""

from __future__ import annotations

import os
from typing import Optional

SERVICE_PREFIX = "csman"
GLOBAL_SERVICE = f"{SERVICE_PREFIX}/_connections"


def _service(project: str) -> str:
    return f"{SERVICE_PREFIX}/{project}"


def db_key(name: str) -> str:
    """数据库备忘的密码键名：db:<名字>（与项目普通密钥共用同一凭据服务）。"""
    return f"db:{name}"


def _keyring():
    import keyring
    import keyring.errors

    return keyring, keyring.errors


def _cred_exists(service: str, key: str) -> bool:
    if os.name != "nt":
        keyring, _ = _keyring()
        try:
            return keyring.get_password(service, key) is not None
        except Exception:
            # 没有可用的 keyring 后端（如无桌面会话的 Linux）时按“未保存”处理
            return False

    import ctypes

    class CREDENTIAL(ctypes.Structure):
        _fields_ = [
            ("Flags", ctypes.c_ulong),
            ("Type", ctypes.c_ulong),
            ("TargetName", ctypes.c_wchar_p),
            ("Comment", ctypes.c_wchar_p),
            ("LastWritten", ctypes.c_ulonglong),
            ("CredentialBlobSize", ctypes.c_ulong),
            ("CredentialBlob", ctypes.c_void_p),
            ("Persist", ctypes.c_ulong),
            ("AttributeCount", ctypes.c_ulong),
            ("Attributes", ctypes.c_void_p),
            ("TargetAlias", ctypes.c_wchar_p),
            ("UserName", ctypes.c_wchar_p),
        ]

    advapi32 = ctypes.windll.advapi32
    # keyring 的 Windows 后端：第一条存 target=service，后续改成 target=username@service
    for target in (service, f"{key}@{service}"):
        cred = ctypes.POINTER(CREDENTIAL)()
        if not advapi32.CredReadW(target, 1, 0, ctypes.byref(cred)):  # 1 = CRED_TYPE_GENERIC
            continue
        try:
            if cred.contents.UserName == key:
                return True
        finally:
            advapi32.CredFree(cred)
    return False


def cred_exists(project: str, key: str) -> bool:
    """凭据管理器里是否存在 csman/<项目> 下的某个 key（免 keyring，快查）。"""
    return _cred_exists(_service(project), key)


def cred_exists_global(name: str) -> bool:
    """全局连接密码是否存在（免 keyring，快查）。"""
    return _cred_exists(GLOBAL_SERVICE, name)


def set_secret(project: str, key: str, value: str) -> None:
    keyring, _ = _keyring()
    keyring.set_password(_service(project), key, value)


def get_secret(project: str, key: str) -> Optional[str]:
    keyring, _ = _keyring()
    return keyring.get_password(_service(project), key)


def delete_secret(project: str, key: str) -> bool:
    keyring, errors = _keyring()
    try:
        keyring.delete_password(_service(project), key)
        return True
    except errors.PasswordDeleteError:
        return False


def copy_secret(project: str, key: str) -> bool:
    """复制密码到剪贴板，返回是否存在该密码。"""
    value = get_secret(project, key)
    if value is None:
        return False
    copy_text(value)
    return True


def copy_text(value: str) -> None:
    """把任意文本复制到剪贴板（GUI / CLI 共用，pyperclip 懒导入）。"""
    import pyperclip

    pyperclip.copy(value)


def check_secrets(project: str, keys: list[str]) -> dict[str, bool]:
    return {k: cred_exists(project, k) for k in keys}


# ---------- 全局连接密码 ----------


def set_global_secret(name: str, value: str) -> None:
    keyring, _ = _keyring()
    keyring.set_password(GLOBAL_SERVICE, name, value)


def get_global_secret(name: str) -> Optional[str]:
    keyring, _ = _keyring()
    return keyring.get_password(GLOBAL_SERVICE, name)


def delete_global_secret(name: str) -> bool:
    keyring, errors = _keyring()
    try:
        keyring.delete_password(GLOBAL_SERVICE, name)
        return True
    except errors.PasswordDeleteError:
        return False


def copy_global_secret(name: str) -> bool:
    """复制全局连接密码到剪贴板，返回是否存在该密码。"""
    value = get_global_secret(name)
    if value is None:
        return False
    import pyperclip

    pyperclip.copy(value)
    return True


def migrate_global_secret(old_name: str, new_name: str) -> bool:
    """全局连接改名时迁移密码，返回是否迁移。"""
    value = get_global_secret(old_name)
    if value is None:
        return False
    set_global_secret(new_name, value)
    delete_global_secret(old_name)
    return True


def migrate_service(old_project: str, new_project: str, keys: list[str]) -> int:
    """把旧项目名下的密码迁移到新项目名下，返回迁移条数。"""
    moved = 0
    for k in keys:
        value = get_secret(old_project, k)
        if value is None:
            continue
        set_secret(new_project, k, value)
        delete_secret(old_project, k)
        moved += 1
    return moved
