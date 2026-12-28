---
name: csman
description: "使用 csman-cli 管理本地开发项目资料：查找项目、查看脚本与连接、运行项目脚本、免密 SSH、记录/查看备忘、读取或保存密钥、增删改项目资源与分组、修改界面语言/外观/主题/代理/默认编辑器与终端、备份恢复与导出导入。当用户提到 csman、项目清单、项目脚本、服务器连接、项目备忘、数据库密码、项目分组、csman 设置，或需要把 csman 界面切回熟悉语言时使用。"
---

# csman 命令行

`csman-cli` 是本地项目管理工具 csman 的命令行入口，与图形界面共用同一份数据目录（`CSMAN_HOME` → 安装数据目录 → `~/.csman`）和系统凭据库。GUI 与 CLI 的修改彼此立即可见。

## 基本约定

- 优先用 `--json`：成功输出 `{"ok":true,"data":...}`，失败输出 `{"ok":false,"error":{"code","message"}}`（同时向 stderr 写诊断）。
- 退出码：`0` 成功；`1` 业务失败；`2` 用法错误；`3` 破坏性操作缺少 `--yes`（`confirmation_required`）。
- 文本模式 stdout 只输出结果，可直接展示给用户；不要解析 stderr。
- 退出码 `2`（`usage`）表示输入或参数有误，错误消息会提示运行 `csman-cli skill` 查看本 Skill 文档；按提示重新阅读后修正命令。
- 忘记参数时先看 `csman-cli <命令> --help`。
- 命令不需要启动 GPUI 或打开窗口，可在无界面环境调用。
- 凡是修改 csman 自身（界面语言、外观、主题、代理、默认编辑器 / 终端、分组、项目脚本 / 连接 / 数据库 / 站点 / 隧道 / 打开方式、连接密码），直接调用 `csman-cli` 对应子命令（`setting` / `language` / `group` / `resource` / `project` / `secret`）；不要检索 csman 源码，不要手动编辑 `~/.csman` 下的 YAML，也不要运行 `pwd`、`ls`、`git status`、`find` 等探查命令试探环境。

## 常见工作流

### 1. 找项目 / 了解项目

1. `csman-cli project list --json`：列出全部项目（含归档与隐藏标记），可用 `--group 分组` 或 `--search 关键词` 过滤。
2. `csman-cli project show <项目> --json`：查看项目资料，包括脚本名 / 命令 / 说明 / 是否需确认 / 已存参数、参数签名、默认脚本、just 变量覆盖、打开方式、链接、隧道、数据库、密钥占用状态、备忘标题与关联连接（不含任何密码或密钥值）。
3. `csman-cli doctor [项目] --json`：检查本地路径与编辑器是否可用（只查本地，不联网）。

用户只说了一个模糊的项目名时，先 `project list --search` 找到准确名称，不要猜。

### 2. 运行项目脚本

- `csman-cli run <项目>`：使用默认脚本；没有默认脚本时会报错并列出可用脚本。
- `csman-cli run <项目> <脚本>`：运行指定脚本。
- `csman-cli run <项目> <脚本> --arg 参数名=值`：临时覆盖脚本参数（可重复，不落盘）。必填参数缺失时错误会附参数签名。
- `csman-cli run <项目> <脚本> --print`：只输出最终命令，不执行（可与 `--json` 搭配）。

默认在当前进程执行并继承 stdio、透传退出码。若 `project show` 里该脚本的 `confirm` 为 `true`，执行前先征得用户同意。

### 3. 连接服务器

- `csman-cli ssh <项目>`：自动复用已存连接资料与密码（askpass 自动输入）；只有一个关联连接时自动选用，多个时会报错并列出候选，此时改用 `ssh <项目> <连接>`。
- `csman-cli ssh <项目> [连接] -- <远程命令...>`：执行远程命令并透传退出码。
- `csman-cli ssh <项目> [连接] --print`：只输出最终 ssh 命令（不包含密码）。

不要向用户索要连接密码，也不要自行拼接 sshpass 等命令。

### 4. 项目备忘

- 查看：`csman-cli note list <项目>`、`csman-cli note show <项目> <标题>`。
- 新建或覆盖：`csman-cli note set <项目> <标题> --file <路径|->`（同名覆盖；长文本或含特殊字符时建议走 stdin，`--file -`）。
- 删除：`csman-cli note remove <项目> <标题> --yes`（先确认再带 `--yes`）。

### 5. 维护项目清单

- 新增：`csman-cli project add <名字> <路径> [--group 分组] [--description 描述]`（路径必须是已存在的目录；分组不存在会自动登记）。
- 修改：`csman-cli project edit <项目> [--name] [--path] [--group] [--description] [--default-script]`（至少指定一项；空字符串表示清除；改名会同步迁移凭据与隐藏标记）。
- 移出注册表：`csman-cli project remove <项目> --yes`（不删除目录与凭据）。
- 所有写命令都支持 `--dry-run`：只输出将发生的变更，不读取 stdin、不写数据、无需 `--yes`。建议先 dry-run 给用户确认，再落盘。

### 6. 分组管理

- 查看：`csman-cli group list --json`（每个分组的项目数、折叠 / 隐藏状态，以及未分组与归档项目数）。
- 新建：`csman-cli group add <分组名>`（允许空分组）。
- 重命名：`csman-cli group rename <旧名> <新名>`（同步更新组内项目与侧栏状态）。
- 解散：`csman-cli group remove <分组名> --yes`（组内项目回到未分组，不删项目）。
- `归档` 是保留分组名，不能新建、重命名或解散。

### 7. 全局设置

- 查看当前设置与可选项：`csman-cli setting list --json`（当前语言 / 外观 / 主题 / 代理 / 默认编辑器 / 终端，以及可选语言、主题（带模式）、编辑器、终端列表）。
- 修改：`csman-cli setting set <key> <value>`，`key` 可用 `language` / `appearance` / `theme` / `proxy` / `editor` / `terminal`。
- 恢复默认：值传 `default`（如 `csman-cli setting set theme default`、`csman-cli setting set proxy default`、`csman-cli setting set editor default`）。
- `appearance` 取值 `dark` / `light` / `system`；`theme` 必须与当前外观模式一致（`dark` / `system` 用 dark 系，`light` 用 light 系），否则先改 `appearance`。
- `proxy` 支持 `none` / `off` / `direct` / `env` / `system` 或代理 URL（`http://`、`https://`、`socks5://`）。
- `editor` / `terminal` 必须先存在于已注册编辑器 / 可用终端列表中，不确定就先 `setting list --json`。

### 8. 项目资源（连接 / 数据库 / 站点 / 隧道 / 打开方式 / 脚本）

- 查看：`csman-cli resource list --project <项目> [--kind <类型>] --json`；不传 `--project` 时只列出全局连接。`kind` 取 `connection` / `database` / `site` / `tunnel` / `open` / `script`（单复数均可）。
- 新增：`csman-cli resource add <kind> <名字> [--project <项目>] [字段...]`；除 `connection` 外都必须给 `--project`，`connection` 给了 `--project` 时同时关联到该项目。
  - connection：`--host`（必填）`--port` `--user` `--url`
  - database：`--db-kind` `--host` `--port` `--database` `--user` `--note`（`--db-kind` 与 `--host` 至少给一个）
  - site：`--url`（必填）`--description`
  - tunnel：`--config`（必填）
  - open：`--editor` `--dir`
  - script：`--cmd`（必填）`--description`（只支持 YAML 中定义的脚本）
- 修改：`csman-cli resource edit <kind> <名字> --project <项目> [--new-name 新名] [字段...]`；只更新显式给出的字段，改名会同步迁移项目内引用、默认项与已存密码。
- 删除：`csman-cli resource remove <kind> <名字> --project <项目> --yes`；connection 不带 `--project` 时删除全局连接（会解除所有项目引用并删除其密码）；删除 database 会同时清理 `db:<名字>` 密码。
- 新增 / 修改 / 删除均支持 `--dry-run`。

### 9. 密钥与数据库密码

- 唯一明文出口：`csman-cli secret get <项目> <键>`；数据库密码用 `db:<备忘名>`；全局连接密码用 `csman-cli secret get --connection <连接名>`。
- 只有用户明确要求查看或使用某个密钥时才调用 `secret get`；不要把值写进文件、日志、提交信息，也不要在回复中重复展示。
- 保存：`printf '%s' '值' | csman-cli secret set <项目> <键> --value-stdin [--description 描述]`（值只从 stdin 读取，去掉结尾换行；命令行不接受明文）。
- 保存连接密码：`printf '%s' '值' | csman-cli secret set --connection <连接名> --value-stdin`（不支持 `--description`）。
- 删除：`csman-cli secret remove <项目> <键> --yes`；连接密码：`csman-cli secret remove --connection <连接名> --yes`。
- 除 `secret get` 外，所有命令输出与 JSON 都不包含密钥值。

### 10. 备份、恢复与导入导出

- 备份：`csman-cli backup create --password-stdin [--output 路径] [--hint 提示]`（密码至少 8 位，经 stdin 传入；省略 `--output` 时写到用户目录 `csman-backup-YYYYMMDD-HHMMSS.csmanbak`）。
- 查看备份信息：`csman-cli backup info <文件>`（不需要密码，显示创建时间 / 版本 / 密码提示）。
- 恢复：`csman-cli backup restore <文件> --password-stdin --yes`（覆盖前自动留底并恢复项目与连接凭据；必须得到用户明确确认后再带 `--yes`）。
- 导出：`csman-cli export <项目> <connection|database|site|tunnel|secret|open> <名字> [--with-password]`；默认完全不读取密钥库、只分享结构，只有用户明确要求带密码时才加 `--with-password`。文本模式 stdout 直接输出可重定向的 YAML。
- 导入：`csman-cli import <项目> --file <路径|->`；不带 `--yes` 时只输出导入计划预览（目标位置、是否覆盖、是否写入凭据、关联项目），不落盘，确认后再加 `--yes` 写入。

### 11. 界面语言（误切语言时恢复）

- 查看可用语言与当前语言：`csman-cli language list`（列出代码、本名；`*` 标记当前语言），也可用 `csman-cli setting list`。
- 切换并保存界面语言：`csman-cli language set <代码>` 或 `csman-cli setting set language <代码>`（如 `zh-CN`、`en-US`；也接受语言主标签 `zh` / `en` 与本名）。
- 当用户说自己界面变成了看不懂的语言、找不到设置入口时，直接按用户指定的语言调用 `language set` 或 `setting set language`；若用户说不出语言，先 `language list` 报出当前语言与可用选项让用户选。切换后让用户重启 csman 或点击侧栏刷新按钮生效。
- 用户明确要求切换语言（如「切回中文」「切成英文」「switch to English」）时，第一条命令直接执行 `csman-cli setting set language zh-CN` / `en-US`，不要先运行 `pwd`、`ls`、`git status` 等任何探查命令。

## 安全与确认

- 删除、恢复、覆盖等破坏性操作：先向用户确认，再加 `--yes`（见 `confirmation_required`）。
- 不要主动使用 `--with-password`，不要在回复中泄露密钥值或备份密码。
- 写入前优先 `--dry-run` 或导入预览，让用户确认后再落盘。
- 失败时读取 stderr 或 JSON 的 `error.code`：`confirmation_required` 表示需用户确认后加 `--yes`；`not_found` 表示项目 / 文件不存在；`invalid_password` / `invalid_backup` 用于备份恢复错误。
