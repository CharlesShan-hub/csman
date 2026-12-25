$ErrorActionPreference = 'Stop'
$gj = Get-Content 'd:\project\csman\lucide_files.json' -Raw | ConvertFrom-Json
$remote = $gj.files |
    Where-Object { $_.name -like '/icons/*.svg' } |
    ForEach-Object { $_.name -replace '^/icons/', '' -replace '\.svg$', '' }
$local = Get-ChildItem 'd:\project\csman\assets\icons\svg' -Filter *.svg |
    ForEach-Object { $_.BaseName }
$all = @($remote) + @($local) | Sort-Object -Unique

$lines = $all | ForEach-Object { '    "' + $_ + '",' }
$out = @(
    '//! Lucide 图标全量名单（由 gen_icon_names.ps1 自动生成，勿手改）。',
    '//! 来源：jsDelivr data API / npm/lucide-static@1.91.0 的 icons/*.svg 名单',
    '//! 与仓库 assets/icons/svg 本地图标名的并集，按字母排序。',
    '',
    '/// 下载图标用的 lucide-static 版本号（与名单生成时保持一致）。',
    'pub const LUCIDE_VERSION: &str = "1.91.0";',
    '',
    '/// 全部图标名（不含 .svg 后缀）。',
    'pub const ICON_NAMES: &[&str] = &['
) + $lines + @('];', '')

Set-Content -Path 'd:\project\csman\csman\src\infra\icon_names.rs' -Value ($out -join "`r`n") -Encoding UTF8
"generated $($all.Count) names"
