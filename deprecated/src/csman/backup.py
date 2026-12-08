"""加密备份与恢复（.csmanbak）。

备份内容：~/.csman 下的注册表 yaml + 已登记的密码。
整个文件用口令加密（AES-256-GCM + PBKDF2-SHA256），密码提示明文存在文件头，
方便事后回忆口令；口令忘了无法恢复。
"""

from __future__ import annotations

import base64
import json
import os
import shutil
from datetime import datetime
from pathlib import Path

from . import __version__
from .config import CONFIG_DIR
from .storage import atomic_write_text

BACKUP_FILES = ("projects.yaml", "connections.yaml", "editors.yaml", "config.yaml")
FORMAT = "csman-backup"
FORMAT_VERSION = 1
KDF_ITERATIONS = 600_000
MIN_PASSWORD = 8
ENV_PASSWORD = "CSMAN_BACKUP_PASSWORD"


def default_name() -> str:
    return f"csman-backup-{datetime.now():%Y%m%d-%H%M%S}.csmanbak"


# ---------- 加密 ----------


def _derive(password: str, salt: bytes) -> bytes:
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.kdf.pbkdf2 import PBKDF2HMAC

    kdf = PBKDF2HMAC(
        algorithm=hashes.SHA256(), length=32, salt=salt, iterations=KDF_ITERATIONS
    )
    return kdf.derive(password.encode("utf-8"))


def _aes(key: bytes):
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM

    return AESGCM(key)


# ---------- 收集 / 还原 ----------


def _collect_files() -> dict[str, str]:
    files = {}
    for name in BACKUP_FILES:
        path = CONFIG_DIR / name
        if path.is_file():
            files[name] = path.read_text(encoding="utf-8")
    if not files:
        raise ValueError(f"没有可备份的配置文件（{CONFIG_DIR}）")
    return files


def _collect_passwords() -> dict:
    """只导出“已登记”的密码：项目密钥、数据库、全局连接。"""
    from . import secrets
    from .connections import load_connections
    from .registry import load_projects

    projects: dict[str, dict[str, str]] = {}
    for project in load_projects():
        keys = list(project.secrets)
        keys += [secrets.db_key(db.name) for db in project.databases.values()]
        found = {}
        for key in keys:
            value = secrets.get_secret(project.name, key)
            if value:
                found[key] = value
        if found:
            projects[project.name] = found

    connections = {}
    for conn in load_connections().values():
        value = secrets.get_global_secret(conn.name)
        if value:
            connections[conn.name] = value
    return {"projects": projects, "connections": connections}


def _restore_passwords(data: dict) -> int:
    from . import secrets

    count = 0
    for project, items in (data.get("projects") or {}).items():
        if not isinstance(items, dict):
            continue
        for key, value in items.items():
            if isinstance(value, str) and value:
                secrets.set_secret(project, key, value)
                count += 1
    for name, value in (data.get("connections") or {}).items():
        if isinstance(value, str) and value:
            secrets.set_global_secret(name, value)
            count += 1
    return count


# ---------- 对外接口 ----------


def read_info(src: str | Path) -> dict:
    """只读文件头（时间 / 版本 / 提示），不需要口令。"""
    wrapper = _load_wrapper(src)
    return {
        "created_at": wrapper.get("created_at") or "",
        "csman_version": wrapper.get("csman_version") or "",
        "hint": wrapper.get("hint") or "",
    }


def create_backup(dest: str | Path, password: str, hint: str = "") -> dict:
    if len(password) < MIN_PASSWORD:
        raise ValueError(f"备份密码至少 {MIN_PASSWORD} 位")
    dest = Path(dest).expanduser()
    payload = {
        "created_at": datetime.now().isoformat(timespec="seconds"),
        "csman_version": __version__,
        "files": _collect_files(),
        "passwords": _collect_passwords(),
    }
    salt = os.urandom(16)
    nonce = os.urandom(12)
    encrypted = _aes(_derive(password, salt)).encrypt(
        nonce, json.dumps(payload, ensure_ascii=False).encode("utf-8"), None
    )
    wrapper = {
        "format": FORMAT,
        "version": FORMAT_VERSION,
        "created_at": payload["created_at"],
        "csman_version": __version__,
        "hint": hint.strip(),
        "kdf": {
            "algorithm": "pbkdf2-sha256",
            "iterations": KDF_ITERATIONS,
            "salt": base64.b64encode(salt).decode("ascii"),
        },
        "cipher": "aes-256-gcm",
        "nonce": base64.b64encode(nonce).decode("ascii"),
        "payload": base64.b64encode(encrypted).decode("ascii"),
    }
    atomic_write_text(dest, json.dumps(wrapper, ensure_ascii=False, indent=2))

    passwords = payload["passwords"]
    return {
        "path": str(dest),
        "files": sorted(payload["files"]),
        "hint": wrapper["hint"],
        "project_passwords": sum(len(v) for v in passwords["projects"].values()),
        "connection_passwords": len(passwords["connections"]),
    }


def restore_backup(src: str | Path, password: str) -> dict:
    from cryptography.exceptions import InvalidTag

    wrapper = _load_wrapper(src)
    try:
        salt = base64.b64decode(wrapper["kdf"]["salt"])
        nonce = base64.b64decode(wrapper["nonce"])
        blob = base64.b64decode(wrapper["payload"])
        plain = _aes(_derive(password, salt)).decrypt(nonce, blob, None)
        payload = json.loads(plain.decode("utf-8"))
    except (InvalidTag, ValueError, KeyError) as e:
        raise ValueError("备份密码错误或文件已损坏") from e

    files = {
        name: text
        for name, text in (payload.get("files") or {}).items()
        if name in BACKUP_FILES and isinstance(text, str)
    }
    if not files:
        raise ValueError("备份里没有 csman 配置文件")

    # 覆盖前把当前配置复制一份，出问题还能手工找回
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    existing = [name for name in files if (CONFIG_DIR / name).exists()]
    backup_dir = None
    if existing:
        backup_dir = CONFIG_DIR / f"restore-bak-{stamp}"
        backup_dir.mkdir(parents=True, exist_ok=True)
        for name in existing:
            shutil.copy2(CONFIG_DIR / name, backup_dir / name)

    for name, text in files.items():
        atomic_write_text(CONFIG_DIR / name, text)

    return {
        "files": sorted(files),
        "backup_dir": str(backup_dir) if backup_dir else "",
        "passwords": _restore_passwords(payload.get("passwords") or {}),
    }


def _load_wrapper(src: str | Path) -> dict:
    src = Path(src).expanduser()
    if not src.is_file():
        raise ValueError(f"备份文件不存在：{src}")
    try:
        wrapper = json.loads(src.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise ValueError("不是有效的 csman 备份文件") from e
    if wrapper.get("format") != FORMAT:
        raise ValueError("不是 csman 备份文件")
    if int(wrapper.get("version") or 0) > FORMAT_VERSION:
        raise ValueError("备份由更高版本的 csman 创建，请先升级")
    if not isinstance(wrapper.get("payload"), str):
        raise ValueError("备份文件缺少内容")
    return wrapper
