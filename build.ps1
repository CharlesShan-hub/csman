# PyInstaller 打包脚本：产出 dist\csman\csman.exe（onedir，启动快）
# 用法：powershell -File build.ps1
$ErrorActionPreference = "Stop"
$env:PYTHONPATH = Join-Path $PSScriptRoot "src"

# 首次打包先装依赖：python -m pip install pyinstaller
# exe 图标跟随设置面板当前选中的图标（读 ~/.csman/config.yaml 的 logo）
$ico = Join-Path $env:TEMP "csman-build.ico"
& python -m csman.assets --ico $ico

& python -m PyInstaller --noconfirm --clean --onedir --name csman `
  --paths src `
  --icon $ico `
  --add-data "assets;assets" `
  --collect-all customtkinter `
  --hidden-import keyring.backends.Windows `
  entry.py

Write-Host ""
Write-Host "打包完成：dist\csman\csman.exe"
Write-Host "自检：dist\csman\csman.exe project-list"
