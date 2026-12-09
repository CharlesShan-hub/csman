# 一键打包当前平台 → dist/csman-v{version}-{win64|linux-{arch}}.zip
# Windows：复用 build-rust.ps1；Linux：arch 取 uname -m（x86_64 / aarch64 两台 Linux 机通用）
# Linux 依赖：cargo、zip；并行度在 ~/.cargo/config.toml 里 [build] jobs 控制
package:
    {{ if os() == "windows" { "pwsh -NoProfile -ExecutionPolicy Bypass -File build-rust.ps1" } else { "just _package-unix" } }}

# Linux 实际打包步骤（package 检测到非 Windows 时自动分发到这里，无需手动调用）
_package-unix:
    #!/usr/bin/env bash
    set -euo pipefail
    root='{{justfile_directory()}}'
    crate="$root/csman"
    ver="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -1)"
    echo "cargo build --release（csman v$ver）…"
    (cd "$crate" && cargo build --release)
    arch="$(uname -m)"
    stage="$(mktemp -d)"
    mkdir "$stage/csman"
    cp "$crate/target/release/csman" "$stage/csman/csman"
    cp -r "$root/assets" "$stage/csman/assets"
    mkdir -p "$root/dist"
    zip_path="$root/dist/csman-v$ver-linux-$arch.zip"
    (cd "$stage" && zip -rq "$zip_path" csman)
    rm -rf "$stage"
    echo "打包完成：$zip_path"
    unzip -l "$zip_path" | tail -3
