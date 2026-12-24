# csman - 项目资源管理器

早上开工，先翻三个终端找项目目录；想连服务器，再去聊天记录里搜 IP；数据库密码躺在某个「最终版2」的表格里；内网后台的地址，只记得「谁好像发过」。

csman 把这些散落在项目周边的东西收进同一张卡片：点开项目，脚本、SSH、数据库、密钥、链接、隧道、打开方式都在眼前。它不接管你的工作流，只负责让你少翻几次聊天记录。

仓库地址：https://github.com/CharlesShan-hub/csman

- 图形界面（GPUI）负责日常维护与浏览，命令行 `csman-cli` 面向脚本与 AI 助手，两者共用同一套实现层、数据目录和系统凭据库
- 项目支持分组、归档、隐藏、搜索与备忘录；脚本从项目 `justfile` 自动读取，支持参数与变量，改完即用
- 密码与密钥值存入系统凭据库（Windows 凭据管理器），不写进 YAML
- 连接全局注册一份、项目按名称引用；单条资源（连接 / 数据库 / 链接 / 隧道 / 密钥 / 打开方式）可导出 / 导入 YAML
- 支持全局加密备份与恢复，以及本地项目体检
- Windows 为完整支持；Linux 为实验性支持

## 安装

从 [Releases](https://github.com/CharlesShan-hub/csman/releases) 下载最新 Windows 便携包 `csman-v0.13.0-win64.zip`，解压到固定目录后双击 `csman.exe`。

压缩包同时包含：

- `csman.exe`：图形界面
- `csman-cli.exe`：命令行工具
- `assets\`：图标、主题等资源

需要终端里直接输入 `csman-cli` 时，把解压目录加入 `PATH`，或打开 ⚙ 设置 →「命令行」一键加入 PATH（也可以直接使用完整路径）。

升级时保留数据目录即可：默认数据放在用户主目录的 `.csman`（Windows 为 `%USERPROFILE%\.csman`），可用环境变量 `CSMAN_HOME` 指定其他目录。程序内也可检查更新与补齐缺失组件。

Linux 可自行构建（实验性支持）；0.12 及以前为 Python 版，已停止维护，需要旧版可从历史标签获取。

## 图形界面

- 侧栏：项目搜索、分组折叠 / 显隐 / 拖拽排序、归档组、新建与右键操作
- 项目详情：脚本、SSH 连接、数据库、密钥、链接、隧道、打开方式、备忘录，资源行尾与 `…` 菜单均可操作
- 设置：分组与行内操作、全局连接、编辑器、界面主题与图标、命令行、备份与恢复、存储与组件检查

## 命令行 `csman-cli`

`csman-cli` 与图形界面读写同一个数据目录和凭据库，适合脚本、自动化和 AI 助手调用。完整用法可运行 `csman-cli --help` 或查看各子命令的 `--help`。

```bash
# 查询项目、脚本、连接与备忘（只读）
csman-cli project list [--group 分组] [--search 关键词]
csman-cli project show <项目>
csman-cli note list <项目>
csman-cli note show <项目> <标题>
csman-cli doctor [项目]

# 运行项目脚本（默认脚本可省略；--arg 临时覆盖参数；--print 只输出命令）
csman-cli run <项目> [脚本] [--arg 参数名=值]
csman-cli run <项目> [脚本] --print

# SSH（唯一连接可省略；后面可接远程命令）
csman-cli ssh <项目> [连接]
csman-cli ssh <项目> [连接] -- <远程命令>

# 读取密码 / 设置与移除密钥
csman-cli secret get <项目> <密钥名>
csman-cli secret get <项目> db:<数据库名>
csman-cli secret set <项目> <密钥名> --value-stdin < 密钥文件
csman-cli secret remove <项目> <密钥名> --yes

# 维护备忘与项目
csman-cli note set <项目> <标题> --file <文件|-> [--dry-run]
csman-cli note remove <项目> <标题> --yes
csman-cli project add <名字> <路径> [--group 分组] [--description 描述] [--dry-run]
csman-cli project edit <项目> [--name 新名] [--path 新路径] [--group 分组] [--description 描述] [--default-script 脚本名] [--dry-run]
csman-cli project remove <项目> --yes

# 备份、恢复与单条资源导入导出
csman-cli backup create --password-stdin [--output 路径] [--hint 提示] < 密码文件
csman-cli backup info <备份文件>
csman-cli backup restore <备份文件> --password-stdin --yes < 密码文件
csman-cli export <项目> <connection|database|site|tunnel|secret|open> <名字> [--with-password]
csman-cli import <项目> --file <文件|-> [--yes]
```

约定：

- 全局 `--json` 统一输出信封：成功 `{"ok":true,"data":...}`，失败 `{"ok":false,"error":{"code","message"}}`；默认输出简洁文本，诊断走 stderr
- 退出码：`0` 成功、`1` 业务失败、`2` 用法错误、`3` 缺少确认（破坏性操作需 `--yes`）
- 写入命令支持 `--dry-run` 预览；`import` 不带 `--yes` 只输出计划，不写盘
- 密码 / 密钥值只通过 stdin 或系统凭据库传递；`secret get` 是唯一明文出口
- `export` 默认不带密码，只有显式 `--with-password` 才包含；`import` 预览不显示凭据值

## AI Skill

`csman-cli` 内置一份给 AI 助手阅读的技能文档，说明完整工作流与安全规则：

```bash
csman-cli skill                 # 把 SKILL.md 输出到 stdout
csman-cli --json skill          # JSON 信封，正文在 data.content
csman-cli skill --dir <目录>    # 写入 <目录>/csman/SKILL.md
csman-cli skill --install       # 自动安装到当前用户已有的 AI 技能目录
```

`--install` 会按顺序查找 `~/.trae-cn/skills`、`~/.trae/skills`、`~/.claude/skills`，写入第一个已存在目录的 `csman/SKILL.md`（都不存在时创建 `~/.trae-cn/skills`）。输入错误或查看 `--help` 时也会提示运行 `csman-cli skill`。

## 从源码构建

环境：Rust nightly（版本由 `rust-toolchain.toml` 锁定）、Windows / Linux。

```bash
cd csman
cargo check --all-targets
cargo test

# Windows：产出 dist\csman-v{版本}-win64.zip
pwsh -File build-rust.ps1
# 或使用 just（Windows / Linux 统一入口）
just package
```

发布包是唯一发布物：zip 内同时包含 `csman.exe` 与 `csman-cli.exe`，也是应用内自动更新的下载源。
