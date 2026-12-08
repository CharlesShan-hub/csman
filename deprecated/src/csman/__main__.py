"""python -m csman 入口；也是 PyInstaller 的打包入口。"""

from .cli import app

if __name__ == "__main__":
    app()
