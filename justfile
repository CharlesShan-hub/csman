# 打包 Windows exe：Rust（GPUI）版 → dist\csman-v{version}-win64.zip
package:
    pwsh -NoProfile -ExecutionPolicy Bypass -File build-rust.ps1

# 打包 Python（Tkinter）旧版：PyInstaller onedir → dist\csman\csman.exe
package-py:
    pwsh -NoProfile -ExecutionPolicy Bypass -File build.ps1
