"""全局配置：~/.csman/config.yaml。"""

from __future__ import annotations

import os
from pathlib import Path

import yaml

from .assets import DEFAULT_LOGO
from .storage import atomic_write_text

CONFIG_DIR = Path.home() / ".csman"
CONFIG_FILE = CONFIG_DIR / "config.yaml"


def _default_terminal() -> str:
    """Windows 用 Windows Terminal，其它平台自动探测可用的终端。"""
    return "wt" if os.name == "nt" else "auto"

DEFAULTS: dict = {
    # 分组显示顺序，V1 静态配置，V2 做 GUI 动态管理
    "groups": [],
    # csman open 使用的编辑器命令
    "editor": "code",
    # 新终端窗口类型：Windows 默认 wt，其它平台 auto（自动探测）
    "terminal": _default_terminal(),
    # GUI 外观：dark / light / system
    "appearance": "dark",
    # GUI 主题名（themes.py）：玄青 / 黛绿 / 竹青 / 米白
    "theme": "玄青",
    # GUI 窗口图标（assets/logos/png 里的名字）
    "logo": DEFAULT_LOGO,
    # GUI 侧栏里收起的分组名（空字符串代表「未分组」）
    "collapsed_groups": [],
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
