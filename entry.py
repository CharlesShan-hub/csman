"""PyInstaller 打包入口（绝对导入，打包用；平时用 python -m csman 即可）。"""

from csman.cli import app

if __name__ == "__main__":
    app()
