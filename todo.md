# 跨平台待办

> 记录 Linux / macOS 尚未完成的工作，以及后续版本的功能候选。当前状态：Windows 完整可用；Linux 已有基础支持但未在真实桌面验证；macOS 暂未支持。
>
> 最近一次验证：Windows 上 `pytest` 35 passed，`csman config terminal` 与设置窗口冒烟正常。

## 现状

- **Windows**：完整支持（终端、PATH、快捷方式、打包）。
- **Linux（实验性）**：已支持终端自动探测、`xdg-open` 打开目录、编辑器路径、SSH askpass（`askpass.sh`）、凭据存在性回退 keyring；GUI 的 PATH 管理暂不自动修改。
- **macOS**：仅 `open` 打开目录、编辑器候选路径、askpass 脚本等零散分支，终端启动会明确报错。

## Linux

### 真实环境验证

- [ ] 在 X11 桌面跑通 `csman gui`、`csman run`、`csman ssh`
- [ ] 在 Wayland 桌面重复验证，重点看终端启动与剪贴板
- [ ] 验证 GNOME Terminal / Konsole / Xfce Terminal / kitty / alacritty 各自的参数是否都能正确打开并保留窗口
- [ ] 验证 `x-terminal-emulator` 软链到非预期终端（mate-terminal、tilix 等）时的兼容性
- [ ] 验证 keyring：Secret Service / KWallet 下保存、读取、删除密码
- [ ] 验证备份导出 / 恢复后密码能写回 keyring

### 功能补齐

- [ ] GUI「命令行」页：评估用 `~/.local/bin/csman` 软链替代现在的禁用提示
- [ ] 剪贴板：检测 `xclip` / `xsel` / `wl-copy`，缺失时给出可操作的提示，而不是抛异常
- [ ] keyring 后端不可用时，在密码相关操作里给出明确提示（而不是静默按“未保存”处理）
- [ ] 终端下拉框可以只显示当前机器实际存在的终端（或标注“未安装”）
- [ ] 编辑器注册：确认 Linux 下直接给可执行文件路径、带参数启动都正常
- [ ] 确认 `darkdetect` 在 GNOME / KDE 下「跟随系统」能拿到正确结果

### 打包与发布

- [ ] PyInstaller Linux 构建脚本（与 `build.ps1` 对应）
- [ ] `.desktop` 文件 + PNG 图标
- [ ] 产物格式选型：AppImage / deb / tar.gz
- [ ] CI 增加 ubuntu 任务：安装 Tk、keyring 依赖并跑测试
- [ ] 文档补充 Linux 安装、依赖、已知限制

## macOS

### 终端与系统集成

- [ ] 终端启动用 `osascript` 调 Terminal / iTerm，并处理 AppleScript 转义
- [ ] `open` 打开目录已可用，补充验证
- [ ] 编辑器解析支持 `.app`（取 `Contents/MacOS/...` 或 `open -a`）
- [ ] 文件选择器使用 macOS 习惯的过滤器，不再出现 exe/lnk 选项
- [ ] 验证 `askpass.sh` + `SSH_ASKPASS_REQUIRE=force` 在 macOS 上可用

### 凭据与剪贴板

- [ ] 验证 keyring 使用 Keychain 的存取、删除、存在性判断
- [ ] 验证 pyperclip 在 macOS 的复制行为

### PATH 与打包

- [ ] PATH：评估 `~/.local/bin` 软链或官方安装方式
- [ ] PyInstaller `.app` 打包、`.icns` 图标、Info.plist
- [ ] GUI 内调用 `csman` CLI 的方式（把 CLI 一起打进 app，或提供 PATH shim）
- [ ] 代码签名 / notarization，避免 Gatekeeper 拦截
- [ ] CI 增加 macOS 任务

## 功能候选（0.4+）

> 0.3.0 发布时讨论过、但刻意没塞进本版的功能，留作后续迭代。

### 脚本管理

- [ ] 脚本收藏 / 置顶 / 自定义排序
- [ ] 脚本搜索过滤（脚本多时按名字快速筛选）
- [ ] 「最近使用」快捷入口（常用脚本 / 项目）
- [ ] 批量隐藏 / 批量取消隐藏脚本

### 配置导出与导入（分享给同事）

- [ ] 按层级导出：全部配置 / 单个项目 / 单条 SSH 连接 / 数据库、链接、密钥等单个资源
- [ ] 导出项目时自动带上它引用的全局连接；只导连接时保持独立可用
- [ ] 导出文件格式：单个可读文件（yaml/json/zip），便于直接发给同事
- [ ] 密码策略按导出对象区分：导出单条 SSH 连接默认明文带密码，导入即用；导出项目默认不含密码，需要时勾选
- [ ] 微信场景优先支持「复制分享串」：导出一段可直接粘贴的紧凑文本，对方在导入框粘贴即可，不必传文件
- [ ] 导入入口：GUI「从外部导入」（支持粘贴分享串）+ CLI（如 `csman export` / `csman import`）
- [ ] 导入冲突处理：重名时可选自动重命名 / 覆盖 / 跳过，并展示引用关系
- [ ] 导入后立即刷新项目列表与详情，给出成功 / 跳过 / 失败汇总

## 共用改造

- [ ] 如果平台分支继续变多，把 `runner.py` 和 GUI 里的平台判断收敛成独立适配层（如 `csman/platform/`）
- [ ] 整理 README 的平台矩阵、安装说明和截图
- [ ] 建立跨平台回归清单：项目增删改、脚本运行、SSH、密码、备份、主题、图标

## 验收标准

- [ ] Linux：安装后能打开 GUI，项目增删改、脚本运行、SSH、密码、备份恢复、主题切换都正常
- [ ] macOS：同上，且 `.app` 双击可启动、命令行可安装使用
- [ ] 两个平台都不影响 Windows 现有行为与测试
