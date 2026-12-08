# Rust（GPUI）打包脚本：cargo build --release → dist\csman-v{version}-win64.zip
# 用法：just package（或 pwsh -File build-rust.ps1）
$ErrorActionPreference = "Stop"

$root = $PSScriptRoot
$crate = Join-Path $root "gpui-preview"

# 版本号取 gpui-preview/Cargo.toml 里第一个 version = "x.y.z"
$ver = (Select-String -Path (Join-Path $crate "Cargo.toml") -Pattern 'version\s*=\s*"([^"]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value

Write-Host "cargo build --release（csman v$ver）…"
Push-Location $crate
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release 失败" }
} finally {
    Pop-Location
}

# 组装包内容（zip 顶层 csman\，与 Python 版结构一致）：
#   csman\csman.exe + csman\assets\
$stage = Join-Path $env:TEMP "csman-rust-package"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$pkg = Join-Path $stage "csman"
New-Item -ItemType Directory -Path $pkg | Out-Null
Copy-Item (Join-Path $crate "target\release\csman.exe") (Join-Path $pkg "csman.exe")
Copy-Item -Recurse (Join-Path $root "assets") (Join-Path $pkg "assets")

$zip = Join-Path $root "dist\csman-v$ver-win64.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -Force
Remove-Item -Recurse -Force $stage

# 应用内自动更新下载的就是裸 exe（updater.rs 找 csman-v{ver}-win64.exe）
$bare = Join-Path $root "dist\csman-v$ver-win64.exe"
Copy-Item (Join-Path $crate "target\release\csman.exe") $bare -Force

$size = "{0:N1} MB" -f ((Get-Item $zip).Length / 1MB)
Write-Host ""
Write-Host "打包完成：$zip（$size）"
Write-Host "更新用裸 exe：$bare"
Write-Host "自检："
Add-Type -AssemblyName System.IO.Compression.FileSystem
$z = [System.IO.Compression.ZipFile]::OpenRead($zip)
Write-Host ("  条目 {0} 个，含 exe：{1}" -f $z.Entries.Count,
    ($null -ne $z.GetEntry("csman/csman.exe")))
Write-Host ("  含 assets/icons/svg：{0} 个文件" -f
    ($z.Entries | Where-Object { $_.FullName -like "csman/assets/icons/svg/*" }).Count)
$z.Dispose()
