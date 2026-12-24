# 开发调试运行：debug 构建 csman 并启动（在 csman/ 目录执行）
# 用「;」连接 sh 与 PowerShell 通用（Windows PowerShell 5.1 不支持「&&」）
run:
    cd csman; cargo run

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
    # macOS 走 .app bundle 打包（见 _package-mac）
    if [ "$(uname -s)" = "Darwin" ]; then
        exec just --justfile "$root/justfile" _package-mac
    fi
    crate="$root/csman"
    ver="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -1)"
    echo "cargo build --release（csman v${ver}）…"
    (cd "$crate" && cargo build --release)
    arch="$(uname -m)"
    stage="$(mktemp -d)"
    mkdir "$stage/csman"
    cp "$crate/target/release/csman" "$stage/csman/csman"
    cp "$crate/target/release/csman-cli" "$stage/csman/csman-cli"
    chmod 755 "$stage/csman/csman" "$stage/csman/csman-cli"
    cp -r "$root/assets" "$stage/csman/assets"
    rm -rf "$stage/csman/assets/custom"
    mkdir -p "$root/dist"
    zip_path="$root/dist/csman-v$ver-linux-$arch.zip"
    (cd "$stage" && zip -rq "$zip_path" csman)
    rm -rf "$stage"
    echo "打包完成：$zip_path"
    unzip -l "$zip_path" | tail -3

# macOS 打包：cargo build → 组装 csman.app（Info.plist + icns 图标）→ zip
# 产物 dist/csman-v{version}-macos-{aarch64|x86_64}.zip，解压出 csman.app 拖进 Applications 即装
# 注意：arch 用 Rust 的命名（uname 的 arm64 会换算成 aarch64），与 updater 的 zip 名匹配逻辑一致
_package-mac:
    #!/usr/bin/env bash
    set -euo pipefail
    root='{{justfile_directory()}}'
    crate="$root/csman"
    ver="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -1)"
    case "$(uname -m)" in
        arm64) arch="aarch64" ;;
        *) arch="$(uname -m)" ;;
    esac
    echo "cargo build --release（csman v${ver}，macOS ${arch}）…"
    (cd "$crate" && cargo build --release)
    stage="$(mktemp -d)"
    app="$stage/csman.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$crate/target/release/csman" "$app/Contents/MacOS/csman"
    cp "$crate/target/release/csman-cli" "$app/Contents/MacOS/csman-cli"
    chmod 755 "$app/Contents/MacOS/csman" "$app/Contents/MacOS/csman-cli"
    cat > "$app/Contents/Info.plist" <<PLIST
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
    <plist version="1.0">
    <dict>
        <key>CFBundleName</key><string>csman</string>
        <key>CFBundleDisplayName</key><string>csman</string>
        <key>CFBundleIdentifier</key><string>com.charlesshan.csman</string>
        <key>CFBundleVersion</key><string>$ver</string>
        <key>CFBundleShortVersionString</key><string>$ver</string>
        <key>CFBundleExecutable</key><string>csman</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        <key>CFBundleIconFile</key><string>csman</string>
        <key>LSMinimumSystemVersion</key><string>11.0</string>
        <key>NSHighResolutionCapable</key><string>True</string>
    </dict>
    </plist>
    PLIST
    # 图标：默认 logo 转 icns；sips 不支持该图或失败时不阻塞打包（.app 无图标也能跑）
    sips -s format icns "$root/assets/logos/png/牛奶猫.png" --out "$app/Contents/Resources/csman.icns" >/dev/null 2>&1 || true
    mkdir -p "$root/dist"
    zip_path="$root/dist/csman-v$ver-macos-$arch.zip"
    (cd "$stage" && zip -rq "$zip_path" csman.app)
    rm -rf "$stage"
    echo "打包完成：$zip_path"
    unzip -l "$zip_path" | tail -3
