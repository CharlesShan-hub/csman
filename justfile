# 打包 Windows exe：Rust（GPUI）版 → dist\csman-v{version}-win64.zip
package:
    pwsh -NoProfile -ExecutionPolicy Bypass -File build-rust.ps1

# Linux 打包（在 Linux / WSL 的 git 仓库里跑）→ dist/csman-v{version}-linux-{arch}.zip
# arch 取 uname -m（x86_64 / aarch64），Windows 上的 WSL 与 Mac 上的 Linux 机共用同一条
# 配方；依赖：cargo、zip（sudo apt install zip）
package-linux:
    #!/usr/bin/env bash
    set -euo pipefail
    root='{{justfile_directory()}}'
    crate="$root/gpui-preview"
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
