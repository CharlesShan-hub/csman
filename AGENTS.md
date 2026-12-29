# AGENTS.md

写给参与开发 csman 的 AI 与开发者。开始改动前先读本文件；产品用法看 `README.md`，版本变更看 `CHANGELOG.md`，开发过程与待办看 `todo.md`。本文件只约定开发，不面向调用 `csman-cli` 的 AI（那类说明在 `csman/skills/csman/SKILL.md`）。

## 项目速览

- csman 是 Rust（edition 2024，nightly 由 `rust-toolchain.toml` 锁定）+ GPUI 0.3 的本地项目管理器。
- 同一份 crate 产出两个二进制：`csman`（GUI）与 `csman-cli`（CLI），共用 `csman/src` 里的实现层、YAML 数据目录与系统凭据库。
- 数据目录默认 `~/.csman`，可用 `CSMAN_HOME` 覆盖。测试只能用临时目录 / 临时 `CSMAN_HOME`，不要读写真实用户数据。
- Windows 为完整支持平台，Linux 为实验性支持；仓库也带 Linux / macOS 打包脚本，但不要假设三端行为一致，平台差异用 `cfg` 隔离。
- 仓库根目录是工程入口（`justfile`、`build-rust.ps1`、`assets/`），Rust crate 在 `csman/`；除根目录文档外，源码与资源都放在各自既有目录，不在 `csman/src` 根目录新增散落模块。

## 常用命令

在 `csman/` 下执行：

```bash
cargo check --all-targets
cargo clippy --all-targets
cargo test
cargo run
```

在仓库根目录执行：

```bash
just run       # 启动 GUI
just package   # 打包当前平台到 dist/csman-v{版本}-*.zip
```

- Windows 也可直接 `pwsh -File build-rust.ps1`。
- 首次编译 GPUI 依赖较慢；不要为此改依赖或构建结构。
- 交付前至少通过 `cargo check --all-targets` 与 `cargo test`；涉及 Rust 代码改动再跑 `cargo clippy --all-targets`，保持零警告。

## 模块地图与代码归属

| 目录 | 职责 |
| --- | --- |
| `csman/src/model/` | YAML 数据模型、读取、写入；所有读-改-写走现有写锁与写层，不要绕过它直接落盘 |
| `csman/src/actions/` | 项目脚本、SSH、终端、编辑器、目录打开、导入导出、图标、行内动作等行为 |
| `csman/src/infra/` | 国际化、内嵌资源、网络代理、系统凭据、PATH、备份、安装与自动更新等基础设施 |
| `csman/src/cli/` | CLI 参数、输出与子命令，只做入口与适配，不复制业务实现 |
| `csman/src/app/`、`csman/src/ui/` | GPUI 应用状态与界面渲染；不承载可复用的核心逻辑 |
| `csman/src/theme/` | 主题色板、主题资源与 `APP_VERSION` |
| `csman/tests/` | CLI 集成测试（`cli_readonly` / `cli_exec` / `cli_write` / `cli_transfer`） |

- 共享行为放实现层（`actions` / `model` / `infra`），GUI 和 CLI 都调用同一份，不要在两边各写一套。
- 新增共享模块按职责归入 `infra/` 等既有目录；移动模块时同步更新所有引用与 `gen_icon_names.ps1` 等脚本内路径。
- 解析、路径转换、命令参数拼装等逻辑优先写成纯函数并配单元测试，避免只能靠 GUI 手测。

## 编码与数据约定

- 只做请求范围内的事，保持现有风格与模块边界，不做无关重构、不顺手加抽象或文档。
- 注释与文档用中文，标识符用英文；只在逻辑不自明时写注释。
- 数据兼容是硬约束：不随意重命名 YAML 字段、CLI 子命令 / 参数、`--json` 信封结构、退出码与 `error.code`；新增配置字段必须可缺省并兼容旧配置。
- `--json` 保持成功 `{"ok":true,"data":...}`、失败 `{"ok":false,"error":{"code","message"}}`；诊断走 stderr，退出码区分成功 / 业务失败 / 用法错误 / 缺少确认。
- 凭据红线：密码与密钥值只进系统凭据库，绝不写入 YAML、日志、测试夹具、报错或文档；`secret get` 是 CLI 唯一明文出口；导出默认不带密码，只有显式 `--with-password` 才带。
- 破坏性操作保持确认机制（CLI 需 `--yes`），支持预览 / `--dry-run` 的命令不要绕过预览直接写盘。

## 国际化与界面

- 所有面向用户的界面、弹窗、状态栏、错误提示与 CLI 文本走 `infra::i18n`，文案在 `assets/locales/<语言>.json`。
- 新增或修改文案必须同步 `zh-CN.json` 与 `en-US.json`，键集合一致、占位符一致；`locale_catalogs_stay_in_sync` 测试会校验。
- 不要翻译作为逻辑或数据标识的内容：YAML 键、图标名、主题 `name`、终端 id、CLI 子命令与 flag、JSON 字段、错误码。
- 主题多语言显示只增加 `name_<语言>`（如 `name_en`），`name` 始终是保存、查找与覆盖的唯一标识。
- 窗口标题更新要同步系统标题栏，不要只改侧栏结构。

## 平台差异与已知坑

- Windows WSL UNC 路径（`\\wsl.localhost\<发行版>\...`、`\\wsl$\...`、`\\?\UNC\...`）解析集中在 `actions/wsl.rs`。不要把它交给 GPUI 的 `open_with_system` / `ShellExecuteW`：后台线程会静默失败。打开目录直接启动 `explorer.exe` 并返回错误；VS Code / Cursor / VSCodium 系编辑器改用 `--remote wsl+<发行版> <Linux 路径>`。
- 运行 WSL UNC 项目的终端 / 脚本时，不要把 UNC 路径设为子进程 `current_dir`（`CreateProcess` 不接受）；按终端分别用 `wt wsl.exe -d ... --cd ...`、`wsl -d ... --cd ...`、`cmd` 的 `pushd`、PowerShell / pwsh 的 `Set-Location`。相关回归测试在 `actions/terminal.rs`、`actions/wsl.rs` 与 `actions/editor.rs`。
- PowerShell 5.1 不支持 `&&`，justfile 与脚本用 `;` 连接命令；PowerShell 路径含单引号时按 `'` → `''` 转义。
- 写入配置文件保持现有原子替换 / 临时文件约定与写锁；改数据层时不要引入 GUI 与 CLI 并发覆盖风险。
- macOS 钥匙串（`infra/secrets.rs`）全部走 `security` CLI 子进程（读 `find-generic-password -w`、写 `add-generic-password -A`、删 `delete-generic-password`），不要用 Security.framework：Login 钥匙串按二进制签名记录授权，framework 直写每次 `cargo run` 重编译后都弹授权窗，且实测 framework 直读 `-A` 条目仍会被 securityd 拦下弹窗，只有 Apple 签名的 security 工具能静默访问（`-A` 放宽 ACL 是用户知情选择）。存储值统一 `b16:` 前缀编码——工具会把非 ASCII 的 `-w` 值静默 hex 编码存储、读取无从还原；子进程输出必须捕获（不污染 `--json`），`-w` 必须带值、禁止交互提示读 `/dev/tty`（GUI 会卡死）。读取 `decode_stored` 兼容历史 `b16:` 与无前缀条目。
- 版本号不止一处：`csman/Cargo.toml`、`csman/Cargo.lock` 中 `csman` 包的 `version`、`theme/mod.rs::APP_VERSION`，以及 `CHANGELOG.md` 的版本标题与底部链接。`Cargo.lock` 里第三方依赖的相同版本号不要误改。

## 工作流程与完成标准

- **未经用户明确要求，不要 `git commit`、`git push` 或创建标签；不要改版本号。** 用户说「先别推」就保持未提交状态。
- 不要覆盖或回退用户的未提交改动；遇到工作区已有修改时只动与本任务相关的部分。
- 用户可见的功能或修复：在 `CHANGELOG.md` 当前开发版本下补条目，条目保持简短，只写用户可感知的变化，不罗列实现细节与数字；过程与验证记录补到 `todo.md`，发布说明与使用文档同步到 `README.md` / `CHANGELOG.md`（避免重复抄写同一内容）。
- 逻辑改动补对应测试；新增测试不依赖网络或真实凭据，不把测试写到仓库外或用户主目录。
- 收尾向用户说明：改了什么、跑了哪些验证、哪些只能在真实 GUI / 系统中手动复测、以及是否尚未提交。
- 不创建无关文件或文档，不提交构建产物（`target/`、`dist/` 等）。

## 进度速览

- 0.14.0 已发布：i18n 中英双语、网络代理、窗口标题合并、单项目刷新、源码目录整理（`infra/`）、WSL UNC 支持。
- 0.15.0 已发布（2026-12-26）：AI 助手（Agent / Chat 双模式、多会话、工具调用 `infra/ai_tools.rs` + 只读白名单免确认、确认通道保活、工具块折叠、IME 修复）、toast 横幅、面板宽度拖拽；key 只进系统凭据库。
- 0.15.1 已发布（2026-12-28）：AI 多套接口配置、敏感文件读取确认、CHANGELOG 精简。
- 0.15.2 已发布（2026-12-29）：AI 多轮工具调用上下文修复、工具输出复制与连续命令分组、提问快捷跳转与回到底部、会话重命名与提问分叉、侧边栏默认宽度与 AI 面板展开修正。
- 0.16.0 待规划：暂无既定方向。
