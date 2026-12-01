"""全局配置：~/.csman/config.yaml。"""

from __future__ import annotations

from pathlib import Path

import yaml

from .assets import DEFAULT_LOGO
from .storage import atomic_write_text

CONFIG_DIR = Path.home() / ".csman"
CONFIG_FILE = CONFIG_DIR / "config.yaml"

DEFAULTS: dict = {
    # 分组显示顺序，V1 静态配置，V2 做 GUI 动态管理
    "groups": [],
    # csman open 使用的编辑器命令
    "editor": "code",
    # 新终端窗口类型：wt（Windows Terminal），找不到时自动回退经典控制台
    "terminal": "wt",
    # 预留给 GUI 的主题
    "theme": "dark",
    # GUI 窗口图标（assets/logos/png 里的名字）
    "logo": DEFAULT_LOGO,
}


def ensure_config() -> bool:
    """配置不存在时写入默认值，返回是否新建了文件。"""
    if CONFIG_FILE.exists():
        return False
    save_config(dict(DEFAULTS))
    return True


def load_config() -> dict:
    merged = dict(DEFAULTS)
    if CONFIG_FILE.exists():
        with CONFIG_FILE.open("r", encoding="utf-8") as f:
            data = yaml.safe_load(f) or {}
        merged.update({k: v for k, v in data.items() if v is not None})
    return merged


def save_config(cfg: dict) -> None:
    atomic_write_text(
        CONFIG_FILE, yaml.safe_dump(cfg, allow_unicode=True, sort_keys=False)
    )
