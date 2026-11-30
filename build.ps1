# PyInstaller 打包脚本：产出 dist\csman\csman.exe（onedir，启动快）
# 用法：powershell -File build.ps1
$ErrorActionPreference = "Stop"

# 首次打包先装依赖：python -m pip install pyinstaller
& python -m PyInstaller --noconfirm --clean --onedir --name csman `
  --paths src `
  --collect-all customtkinter `
  --hidden-import keyring.backends.Windows `
  entry.py

Write-Host ""
Write-Host "打包完成：dist\csman\csman.exe"
Write-Host "自检：dist\csman\csman.exe project-list"
