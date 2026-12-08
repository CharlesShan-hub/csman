"""justfile 解析：提取 recipe 名供一键运行。"""

from __future__ import annotations

import re
from pathlib import Path
from typing import Optional

JUSTFILE_NAMES = {"justfile", ".justfile"}

# 匹配 justfile 的 recipe 行，如 "build:"、"dev *args='':"；":=" 赋值行另行排除
RECIPE_RE = re.compile(r"^([A-Za-z_][A-Za-z0-9_-]*)(?:\s+[^:]*?)?\s*:(?!=)")


def find_justfile(project_dir: Path) -> Optional[Path]:
    for entry in project_dir.iterdir():
        if entry.is_file() and entry.name.lower() in JUSTFILE_NAMES:
            return entry
    return None


def parse_recipes(justfile: Path) -> list[str]:
    """提取 justfile 里的 recipe 名（跳过注释、缩进命令体、变量赋值、私有 _ 开头）。"""
    recipes: list[str] = []
    for raw in justfile.read_text(encoding="utf-8", errors="ignore").splitlines():
        if not raw or raw[:1] in (" ", "\t"):  # 跳过缩进的命令体
            continue
        line = raw.strip()
        if line.startswith("#"):
            continue
        if line.startswith("@"):  # @recipe: 静默 recipe
            line = line[1:].strip()
        if ":=" in line:  # 变量赋值 / alias
            continue
        m = RECIPE_RE.match(line)
        if m:
            name = m.group(1)
            if not name.startswith("_") and name not in recipes:
                recipes.append(name)
    return recipes
