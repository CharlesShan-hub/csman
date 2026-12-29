# csman CLI 计划（v0.13.0）

## 定位

CLI 是**给 AI（以及脚本 / 自动化）用的无交互核心入口**：读项目资料、跑脚本、查凭据、记备忘、做备份恢复。
不做 GUI 的 1:1 镜像——凡是要靠鼠标点选、看颜色、调外观、装软件才成立的动作，一律留在 GUI。
CLI 与 GUI 共用同一份数据目录（`CSMAN_HOME` → 安装数据目录 → `~/.csman`）、YAML 与系统凭据库，改完互相可见。

## 边界：纳入 vs 排除

### 纳入（核心）

| 场景 | 命令 | 为什么是核心 |
| --- | --- | --- |
| 找项目 / 看资料 | `project list`、`project show`、`doctor` | AI 第一步永远是「这个项目有什么」：路径、脚本、连接、库、链接、备忘 |
| 跑脚本 | `run` | 解析 justfile / 参数 / 项目变量后直接执行，AI 不用自己拼命令 |
| 打开连接 | `ssh` | 这是 CLI 比手敲 `ssh` 更有价值的地方：复用已存的地址 / 端口 / 用户与密码，askpass 自动输入免手输密码，直接进会话或跑远程命令 |
| 取凭据 | `secret get` | 显式取单个密钥 / 数据库密码，供后续操作 |
| 读写备忘 | `note list / show / set / remove` | AI 记录部署步骤、排查结论最自然的落点 |
| 项目登记维护 | `project add / edit / remove` | AI 可以把新仓库登记进来、改分组 / 描述 / 默认脚本 |
| 备份恢复 | `backup create / info / restore` | 数据安全兜底，复用现有加密备份格式 |
| 体检 | `doctor` | 路径失效、编辑器失效、连接引用缺失等快速巡检 |

### 排除（留在 GUI）

- 外观与偏好：主题 / 暗亮 / logo / 图标与图标搜索 / 行内操作配置 / 拖拽排序 / 侧栏折叠与隐藏开关
- 安装与运维：安装引导、存储位置移动、应用内更新、数据迁移
- GUI 专属展示状态：选中项目、设置页状态、归档可见性、隐藏项目 / 组
- 交互式动作：新开终端窗口、在编辑器 / 浏览器打开、弹确认框、选择器
- 外围资源的完整 CRUD（链接、隧道、数据库、打开方式、编辑器）：首版不做逐条命令，需要时走 `import` / `export` YAML 或 GUI
- 隧道启动、链接打开：AI 自己能起进程 / 取 URL，`project show` 里给足信息即可

## 全局约定（AI 友好）

- **独立控制台程序 `csman-cli`**（推荐，见「待确认」1）：Windows 上 GUI 版 `csman.exe` 是 GUI 子系统，没有控制台、父进程也不等它退出，做管道输出和退出码不可靠；`csman-cli.exe` 是控制台子系统，天然适配 AI 的 stdout 捕获。GUI `csman.exe` 完全不动。
- 子命令用嵌套式 `csman-cli <域> <动作>`（`project list`、`note set`），不再沿用旧版 `project-add` 扁平命名。
- `--json`（全局）：stdout 只输出一个 JSON 文档，统一信封 `{"ok": true, "data": ...}` / `{"ok": false, "error": {"code": "...", "message": "..."}}`；人类可读的提示 / 进度走 stderr；不加 `--json` 时输出简洁文本（表格 / 键值）。
- 非交互：绝不等待终端输入；破坏性操作用 `--yes` 放行（没给时报错退出，不弹问）；写操作支持 `--dry-run` 只输出将发生的变更。
- 密码规则：命令行参数不收明文密码（防进程列表 / 历史泄露）；密码走 `--password-stdin` 或环境变量；列表 / 详情默认脱敏，只显示「已设置 / 未设置」；唯一明文出口是显式的 `secret get`。
- 退出码：`0` 成功；`1` 业务失败（不存在、缺必填参数、IO 失败）；`2` 用法错误；`3` 缺 `--yes` 未执行；`run` / `ssh` 执行子进程时透传子进程退出码。
- 数据读写只走 `model::load_all` 与 `model::write::*`，不直接手拼 YAML；凭据走 `secrets`。

## 命令草案

### 只读

- `project list [--group G] [--search 关键词] [--json]`
  列出全部项目（含归档、隐藏，带状态标记）：名称、路径、分组、描述、默认脚本。
- `project show <项目> [--json]`
  完整资料：路径（含是否存在）、分组、描述、默认脚本；脚本（参数签名、隐藏 / 免确认、备注、已存默认参数）；连接（地址、是否已存密码）；打开方式（含默认）；链接；隧道（config 路径）；数据库（类型、地址、用户、备注、是否已存密码）；密钥键（描述、是否已存）；备忘标题列表；just 变量名（是否被覆盖）。**不含任何密码 / 密钥值**。
- `note list <项目> [--json]`：标题 + 摘要（复用 `Note::summary`）。
- `note show <项目> <标题> [--json]`：完整正文。
- `doctor [项目] [--json]`：复用 `actions::health::check_all`。
- `version` / `--version`。

### 执行

- `run <项目> [脚本] [--arg 名=值 ...] [--print]`
  - 省略脚本：取 `default_script`；没有默认值时报错并列出可用脚本，不猜。
  - 参数：YAML `script_args` 为默认，`--arg` 临时覆盖（不落盘）；必填缺失时报错并给出参数签名；值引用规则复用 `build_script_cmd`。
  - 项目 just 变量覆盖：复用 `with_just_sets` 注入 `just --set`。
  - `--print`：只输出最终命令，不执行。
  - 执行：切到项目目录，继承 stdio，透传退出码；不新开终端窗口。GUI 的「运行前确认」不拦 CLI（显式调用视为确认；拿不准先 `--print`）。
- `ssh <项目> [连接] [-- 远程命令...] [--print]`
  - **优先能力：免密码**。直连时复用 `ssh_command` 与 `actions::ssh` 的 askpass 机制，连接存有密码就自动输入，不用手敲；没有存密码时回退到正常 ssh 认证（密钥 / 交互输入）。
  - 省略连接：项目只有一个连接就直接用它；多个连接时报错并列出可选连接，不猜。
  - `-- 远程命令...`：透传为 `ssh ... <命令>`，适合 AI 直接远程执行（如 `csman-cli ssh 项目 生产 -- systemctl status nginx`），退出码透传。
  - `--print`：只输出最终 `ssh ...` 命令，不执行、不带密码。
- `secret get <项目> <键>` / `secret get --connection <连接名>`
  - stdout 只输出值（方便 `$(csman-cli secret get ...)`）；数据库密码用 `db:<备忘名>` 作键。加 `--json` 时走统一信封。

### 写入（限量、安全）

- `note set <项目> <标题> --file -|<路径>`：正文从 stdin 或文件读，避免命令行转义；同名覆盖，空标题拒绝。
- `note remove <项目> <标题> --yes`。
- `project add <名字> <路径> [--group 分组] [--description 描述]`：路径必须是已存在目录；重名报错；分组不存在时自动加入 `config.groups`。
- `project edit <项目> [--name 新名] [--path 路径] [--group 分组] [--description 描述] [--default-script 脚本]`：改名的凭据迁移与写回复用 GUI 同套函数。
- `project remove <项目> --yes`：只移出注册表，不删磁盘文件。
- `secret set <项目> <键> --value-stdin [--description 描述]` / `secret remove <项目> <键> --yes`。
- `backup create [-o 路径] [--hint 提示] --password-stdin [--json]`
- `backup info <文件> [--json]`（不需要口令）
- `backup restore <文件> --password-stdin --yes [--json]`：复用 `backup::restore_backup`，覆盖前自动 `restore-bak-<时间>` 留底；完成后提示 GUI 需重新加载。

### 分享导入导出（后续阶段）

- `export <项目> <类型> <名字>`：类型 `connection / database / site / tunnel / secret / open`，复用 `actions::export`，默认不带密码（显式 `--with-password` 才含）。
- `import <项目> --file <路径|-> [--yes]`：先把 `actions/import.rs` 里绑在 `CsmanApp` 上的解析与写入抽成纯函数，CLI 输出预览后再落盘。

## 架构原则：唯一实现层（GUI / CLI 共用）

沿用 Python 版思路——业务实现只有一份，GUI 与 CLI 都只是薄入口：

- **实现层**：`model`（实体 / 文件 / config / write）、`secrets`、`backup`、以及 `actions` 里的纯逻辑（脚本命令拼接与 `--set` 注入、ssh 命令、体检、导出、导入解析）。这一层不出现 `CsmanApp`、`Context`、gpui 类型。
- **入口层**：`app/` 只做「内存缓存 + 调实现层 + 刷新界面」；`ui/` 只做渲染与交互；`cli/` 只做参数解析、调实现层、格式化输出。业务规则不在两边各写一遍。
- **差异只在「执行壳」**：同一份执行计划——`actions::build_run_command` 产出脚本最终命令、`actions::ssh_invocation` 产出 `SshInvocation { program, args, command, env }`——GUI 拿去新开终端窗口，CLI 拿它在当前进程执行并透传退出码；同一个 `ImportPlan`，GUI 弹确认框，CLI 看 `--yes`；同一份数据写入，GUI 写后 `cx.notify()`，CLI 写后打印结果。
- **现状盘点**：已能直接共用——`model::write::*`、`model::config`、`backup::*`、`secrets`、`health::check_all`、`actions::export::export_*`、`actions::script_run::build_script_cmd`、`actions::ssh::ssh_command`；还绑在 `CsmanApp / Cx` 上需抽离——`actions/import.rs::import_yaml`（拆解析 → 预览计划 → 落盘）、`actions/export.rs::export_row_yaml`（改收数据切片）、`actions/row.rs::row_action`、`ui/detail/notes.rs` 的备忘写入、`app/data_ops.rs` 的部分增删改；`actions/mod.rs` 的 `copy_text / open_folder / open_url` 属 GUI 胶水，与纯逻辑分开即可。
- **硬约束**：实现层模块禁止 `use gpui`；CLI 入口不初始化 GPUI、不加载主题 / 资产、不开窗口。单 crate 先把约定跑顺；若以后想要编译期强制（CLI 不链接 gpui），可把实现层拆成独立 workspace crate `csman-core`，本轮不做。

## 实现要点

1. **拆分共享库**：新增 `src/lib.rs` 暴露实现层，`src/main.rs` 保留为 GUI 薄壳；CLI 入口放 `src/bin/csman-cli.rs` + `src/cli/`（clap 定义、输出格式、退出码、每个子命令的薄封装）。
2. **补写入层**：现有 `model::write::*` 已覆盖大部分；缺的 `note set/remove`、`project add` 等补进 write 层，GUI / CLI 共用同一函数。
3. **并发保护**：写操作加轻量文件锁（如 `config_dir/.lock`）；GUI 窗口重新获得焦点时调用 `reload_data()`，避免 CLI 改完后 GUI 用旧内存回写覆盖。
4. **依赖**：只加 `clap`（derive）做参数解析；JSON 复用现有 `serde_json`。
5. **打包与更新（清单驱动 + 启动自愈）**：`build-rust.ps1`、`justfile` 的 Linux / macOS 打包都要多带 `csman-cli`（Windows 为 `csman-cli.exe`；macOS 放 `csman.app/Contents/MacOS/`）；GUI 内置组件清单（同版本随行文件列表），更新器按清单解压并同步替换全部组件（含各自 `.old` 备份与回滚）；GUI 启动时后台检查清单组件，缺失则自动下载同版本 zip 补齐（只解白名单文件、校验大小 / 哈希、失败下次重试）。这同时解决 0.12.0 旧更新器不会带出 `csman-cli` 的一次性过渡，以及未来新增伴随 app 的无缝补装。`Cargo.toml` 加 `default-run = "csman"` 避免 `cargo run` 二义；`install.rs::install_into` 复制自身时一并复制同目录下存在的 `csman-cli`。设置 · 介绍页加入「组件检查」卡片，列出各组件状态，缺失时可点击拉取（手动触发复用同一自愈逻辑）。
6. **测试**：CLI 集成测试用临时 `CSMAN_HOME`（不碰真实配置与凭据）；已有 `script_run` 单测继续覆盖命令拼接。

## 开发步骤（一步一步来）

每步独立可停：GUI 始终可用、行为不退化；每步结束跑一次 `cargo check` / 相关测试 + 手工冒烟，并补一条 CHANGELOG 0.13.0 草稿。

### 步骤 1：拆出共享库（纯结构搬迁）— 已完成

- 新增 `src/lib.rs` 汇总模块声明并导出；`src/main.rs` 缩成只启动 GPUI 的薄壳，入口逻辑挪进 lib。
- 不新增功能，不改任何界面 / 数据行为。

完成标准：`cargo check` 零警告；GUI 冒烟通过（启动、切换项目、设置弹窗）。

### 步骤 2：实现层解绑 UI（GUI 行为不变）— 已完成

- 备忘录写入从 `ui/detail/notes.rs` 下沉到 `model::write::project`（`set_note` / `remove_note`），GUI 改调它。
- 项目增删改（add / edit / rename / remove）从 `app/data_ops.rs` 下沉到 `model::write::project`。
- `actions/import.rs::import_yaml` 拆成纯的解析 + 变更计划 + 落盘；`actions/export.rs::export_row_yaml` 改收数据切片，不再依赖 `CsmanApp`。
- 「纯逻辑模块不 `use gpui`」的约定落到目录注释，后续新代码照此。

完成标准：GUI 的新建 / 修改 / 删除项目、备忘录编辑、导入导出冒烟通过；`cargo test` 通过。

### 步骤 3：`csman-cli` 骨架 + 只读命令 — 已完成

- 加 `clap`（derive）；新增 `src/bin/csman-cli.rs` 与 `src/cli/`（`args.rs` 参数定义、`output.rs` 输出格式与退出码、`read.rs` 只读命令薄封装、`mod.rs` 分发）；`Cargo.toml` 加 `default-run = "csman"`，避免两个 bin 后 `cargo run` 二义。
- 全局 `--json` 统一信封（`{"ok":true,"data":...}` / `{"ok":false,"error":{"code","message"}}`）、默认人类可读文本、退出码（0 成功 / 1 业务失败 / 2 用法错误，用法错误在 `--json` 下同样给 JSON 信封）。
- 命令：`version`、`project list [--group] [--search]`、`project show <项目>`、`note list <项目>`、`note show <项目> <标题>`、`doctor [项目]`；只调用 `model` / `actions::health`，不初始化 GPUI、不写数据。
- 集成测试 `tests/cli_readonly.rs` 用临时 `CSMAN_HOME`，不碰真实配置与凭据；库测试 27 项 + CLI 集成测试 5 项全过，`cargo check --all-targets` 零警告。

完成标准：上述命令在有数据的目录和临时目录都能跑；`--json` 输出合法且字段稳定；GUI 不受影响。

### 步骤 4：执行命令 `run` / `ssh` / `secret get` — 已完成

- 共享实现层：`actions::script_run::build_run_command`（合并 `script_args` 与临时 `--arg`、校验参数名、必填缺失附参数签名、复用 `build_script_cmd` 与 `with_just_sets`）、`actions::ssh::ssh_invocation`（`SshInvocation { program, args, command, env }`，含连接密码 askpass 环境；`connect_ssh` 改为复用，GUI 行为不变）、`actions::script_run::quote_arg` 改为 `pub(crate)` 供远程命令展示转义。
- CLI：`src/cli/context.rs` 抽出加载 / 查找项目的共享上下文；`exec.rs` 实现 `run` / `ssh`；`secret.rs` 实现 `secret get`。`run` / `ssh` 在当前进程直接执行（继承 stdio、透传子进程退出码，不新开终端窗口），`--json` 只允许与 `--print` 搭配（直接执行时返回用法错误，避免污染 stdout）。
- `run`：默认脚本解析（无默认 / 找不到报错并列出可用脚本）、`--arg` 临时覆盖、`just --set` 注入、`--print` 只输命令（JSON 含 project / script / command / cwd / executed）。
- `ssh`：省略连接时唯一连接自动选用、多连接报 `ambiguous_connection` 并列出候选、`-- 远程命令` 透传、存有密码时 askpass 自动输入、`--print` 只输出命令且不带密码。
- `secret get`：项目密钥 / `db:<名>` / `--connection`；已确认允许明文输出——普通文本模式 stdout 只输出值（方便 `$(...)`），`--json` 放统一信封 `data.value`。
- 新增集成测试 `tests/cli_exec.rs`（临时 `CSMAN_HOME` + 唯一连接名）：覆盖默认脚本、参数合并与覆盖、参数签名错误、真实执行与退出码 7 透传、ssh 打印 / 连接选择 / 远程命令转义 / 不泄露 askpass 密码环境、secret get 用法与缺失提示。

完成标准：测试项目里带参数脚本、变量覆盖、远程命令 `echo` 均正确执行且退出码透传；缺必填参数 / 缺连接时报错可读并列出可选值。

### 步骤 5：写入命令 + 并发保护 — 已完成

- 写入命令：`note set / remove`、`project add / edit / remove`、`secret set / remove`。
- 约定：`--yes`（破坏性操作）、`--dry-run`、`--value-stdin / --file -`（不收命令行明文）、错误的 `--yes` 退出码 `3`。
- 文件锁（`config_dir/.lock`）包住写入；GUI 窗口重新获得焦点时 `reload_data()`，防 CLI 修改被旧内存覆盖。

完成标准：临时目录里增删改一轮后数据与 YAML 一致；GUI 开着时用 CLI 改完，切回窗口能看到变化；锁生效不损坏文件。

实现记录：

- 模型层：`model::write::lock_writes()`（`File::lock` / RAII `WriteLock`，锁文件 `config_dir/.lock`）包住全部 YAML 读-改-写（`upsert_project` / `remove_project_entry` / `set_note` / `mutate_project` / `mutate_all_projects` / `save_config` / 连接与编辑器增删改 / `rename_connection_refs` 等），避免嵌套加锁；`upsert_project` 改为返回规范化后的 `(项目名, 路径)`，抽出不落盘的 `validate_project` 供 `--dry-run` 复用同一套校验；新增 `set_default_script`、共享的改名联动 `after_project_rename`（`migrate_project_secrets` 迁移凭据 + `rename_hidden_project` 同步 config 隐藏标记）、`config::ensure_group` 自动登记分组。GUI 项目保存改调共享函数，不再各自维护改名逻辑。
- CLI：新增 `cli/write.rs` 实现全部写命令，`output.rs` 增加退出码 `3` 与 `confirmation_required`；仅删除类操作（`note remove` / `project remove` / `secret remove`）缺 `--yes` 时报错不执行，`--dry-run` 不需要 `--yes` 且不读取 stdin / 不写 YAML / 不写凭据；`secret set` 支持 `--description`（未传保留已有描述），普通密钥会确保 `secrets` 映射有条目以便 `project show` 可见，`db:<名>` 只校验数据库存在并写凭据、不写 `secrets` 映射；所有写命令输出（含 `--json`）不含密钥值。
- GUI：`CsmanApp` 保存窗口激活订阅，启动窗口时注册 `observe_window_activation`，重新获得焦点即 `reload_data()` 并按项目名找回当前选中；所有写操作经文件锁，CLI 外部修改后切回窗口即可见。
- 集成测试 `tests/cli_write.rs`（临时 `CSMAN_HOME` + 带进程号的唯一项目名 / 键名，系统凭据自动清理）：覆盖 note / project / secret 各写命令、dry-run 不落盘/不读 stdin、删除类 `--yes` 退出码 `3` 与 `confirmation_required`、改名迁移凭据与隐藏标记 / 分组登记、`--default-script` 校验与清空、`secret set` 保留旧描述 / 明文不外泄 / `secret get` 读回、6 个并发子进程写同一项目不丢更新与 `.lock` 存在；7 项测试全过。

### 步骤 6：备份恢复与导入导出 — 已完成

- `backup create / info / restore`（密码走 stdin，restore 需 `--yes`，覆盖前留底，复用 `backup::*`）。
- `export <项目> <类型> <名字>`（默认不带密码，`--with-password` 才含）。
- `import <项目> --file <路径|-> [--yes]`（先输出导入计划预览，复用步骤 2 拆出的纯逻辑）。

完成标准：备份 → 恢复、导出 → 导入在临时目录 round-trip 成功；损坏文件 / 错密码报错清楚。

实现记录：

- 共享实现层：`actions::export` 新增按名导出 `canonical_kind`（支持别名：connection / ssh-connection、database / db、secret / key、site / link、tunnel、open）、`names_for_kind` 与 `export_named_yaml`（`with_password=false` 时完全不访问密钥库，只有 `--with-password` 才读密码 / 密钥值）；`actions::import` 的纯逻辑与计划类型经 `actions/mod.rs` 统一导出，`import_message` 在名称为空时回退到项目行键名（密钥导出 YAML 没有 name 字段）；`backup::create_backup` / `restore_backup` 内部持 `model::lock_writes()` 文件锁，与 GUI、CLI 的 YAML 写入互斥。
- CLI 备份：`backup create [--output 路径] [--hint 提示] --password-stdin`（省略输出路径写到用户目录 `csman-backup-YYYYMMDD-HHMMSS.csmanbak`）、`backup info <文件>`（不解密）、`backup restore <文件> --password-stdin --yes`；缺 `--password-stdin` 为用法错误（退出码 2），空密码 `invalid_value`，密码少于 8 位 `invalid_password`；restore 缺 `--yes` 退出码 3（`confirmation_required`）且不读 stdin；覆盖前留底（`restore-bak-<时间戳>`）与凭据恢复复用 `backup` 共享层；错误码细分 `not_found`（文件不存在）/ `invalid_password`（密码错误或密文损坏）/ `invalid_backup`（不是有效 csman 备份或版本过高）。
- CLI 导出 / 导入：`export <项目> <类型> <名字> [--with-password]` 文本模式 stdout 直接输出 YAML 原文（可重定向 / 管道），`--json` 返回 `{project, type, name, with_password, yaml}`；资源不存在报 `not_found` 并列出可用名字，非法类型报用法错误。`import <项目> --file <路径|-> [--yes]` 始终先解析并生成导入计划：不带 `--yes` 只输出预览（成功退出码 0，不写盘，`applied:false` / `needs_confirmation:true`），带 `--yes` 才调用 `apply_import` 落盘；预览 JSON `{type, name, scope, project, section, key, overwrite, writes_password, attach_to}` 与文本均不含任何密码 / 密钥值；解析 / 计划错误为 `invalid_import`，应用失败为 `write_error`。
- 集成测试 `tests/cli_transfer.rs`（临时 `CSMAN_HOME` + 带进程号唯一项目名 / 键名，系统凭据自动清理）：备份 → 信息 → 改配置与凭据 → 恢复 round-trip（内容与凭据回滚、覆盖前留底可查）、省略 `--output` 的默认路径、缺 `--password-stdin` 退出码 2、缺 `--yes` 退出码 3、错密码 / 短密码 / 文件不存在 / 非备份文件 / 密文被改坏报错清晰；导出默认不含密码与 `--with-password` 含密码（密钥 / 数据库密码经 `secret get` 校验）、类型别名、连接 / 隧道 / 打开方式导出、资源 / 项目不存在报错；导出 → 导入 round-trip（文件与 stdin、站点 / 密钥 / 数据库 / 全局连接关联项目、未带 `--yes` 仅预览不落盘、再次预览显示覆盖、落盘后凭据可读回、预览与结果不泄露明文）、非法类型 / 损坏 YAML / 文件缺失 / 项目不存在报错；4 项测试全过，`cargo check --all-targets` 零警告。

### 步骤 7：打包、更新与发布收尾 — 已完成

- `build-rust.ps1`、`justfile`（Linux / macOS）打包多带 `csman-cli`（Windows 为 `csman-cli.exe`；macOS 放 `csman.app/Contents/MacOS/`）。
- GUI 内置组件清单；`updater.rs` 按清单解压并替换全部组件（备份 / 回滚 / 清理 `.old` 覆盖全部组件）。
- 启动自愈：后台检查缺失组件并下载同版本 zip 补齐；设置 · 介绍页加「组件检查」卡片，显示组件状态、缺失时提供拉取按钮。
- `Cargo.toml` 加 `default-run = "csman"`；`install_into` 复制同目录的 `csman-cli`；补 CHANGELOG 0.13.0、CLI 帮助文案与 README 段落（若有 CLI 章节）。

完成标准：`just package` 产物含两个可执行文件且都能运行；模拟更新后两个都更新到新版本；模拟删除 `csman-cli` 后启动 GUI / 点击介绍页拉取都能补齐；手工冒烟清单全过。

实现记录：

- 打包：`build-rust.ps1` 组装阶段复制 `target\release\csman-cli.exe` 到 `csman\csman-cli.exe`，zip 自检输出两个 exe 的在位情况；`justfile` 的 `_package-unix` 复制 `target/release/csman-cli` 到 `csman/csman-cli`、`_package-mac` 复制到 `csman.app/Contents/MacOS/csman-cli`，两者都 `chmod 755`；`Cargo.toml` 已有 `default-run = "csman"`。`install.rs` 新增 `copy_sibling_cli` 并由 `install_into` 调用（同目录有 `csman-cli` 则复制、缺失跳过，目标与源相同跳过）。
- 组件清单与多组件更新：`updater.rs` 内置平台清单 `MANIFEST`（主程序 + 命令行：`label` / `file_name` / `zip_path` / `min_bytes`，Windows `csman.exe` + `csman-cli.exe`、macOS 同在 `Contents/MacOS`、Linux 同在 `csman/`）；`inspect_components` / `inspect_in` / `missing_in` 检查存在与最小字节数；更新时按清单从 zip 解压到独立暂存目录 `temp_dir()/csman-update/stage-{tag}-{pid}-{nanos}`（条目优先匹配预期路径、回退任意层级同名），全部组件校验通过后才逐个备份为 `<file_name>.old` 再放置新文件，任一失败调用 `rollback` 删除新文件并恢复备份；`cleanup_old` 清理清单内全部 `.old`。
- 自愈与介绍页：`repair_in` 只补缺失 / 残缺组件（临时文件 + 改名，已有有效组件不动，全在位直接返回空），`repair_components` 仅在确有缺失时下载同版本发布 zip（`same_version_zip_url` 按 `v{版本}` 与发布包命名约定拼 GitHub Release 地址）。`CsmanApp` 新增 `components` / `component_repair` 状态，`load()` 与 `open_settings()` 刷新；`app/update.rs` 新增 `startup_component_check`（启动时检查，缺失才后台补齐，开发构建跳过避免覆盖 target 产物）与 `repair_components`（后台线程 + 通道 + 定时轮询刷新状态）；`lib.rs::main_body` 创建窗口后调用启动检查；`ui/settings/pages/about.rs` 新增「组件检查」卡片：逐项显示组件名 / 文件名 / 大小 / 就位或缺失（不完整标出最小要求），展示补齐中 / 成功 / 失败状态，缺失时提供「拉取补齐」（失败后为「重新拉取」）按钮。
- 文案与文档：CLI `--help` 的 `long_about` 说明与图形界面共用数据目录；CHANGELOG 0.13.0 补打包 / 多组件更新 / 组件检查 / 自愈条目；README 重写为 0.13.0 Rust 版安装、图形界面、`csman-cli` 与 AI Skill 说明；CHANGELOG 顶部过期待办迁入本文件「功能候选」。
- 验证：`cargo check --all-targets` 零警告；`cargo test` 全过（库单测 34 项含 updater 组件清单解压 / 缺组件拒绝 / 多组件替换与 `.old` 清理 / 失败回滚 / 自愈只补缺失与残缺组件 / 同版本地址、install `copy_sibling_cli`；CLI 集成测试 `cli_readonly` 6 + `cli_exec` 5 + `cli_write` 7 + `cli_transfer` 4）。
- 打包与冒烟：版本收尾为 `0.13.0`（`Cargo.toml`、`theme::APP_VERSION`、CHANGELOG 日期 2026-12-24，`cargo check --all-targets` 零警告、`cargo test` 全过）；`pwsh -File build-rust.ps1` 产出 `dist\csman-v0.13.0-win64.zip`（10.0 MB，207 个条目，自检 `csman=True / csman-cli=True`，含 77 个 SVG 图标）；解压后 `csman-cli.exe version --json` 返回 `{"ok":true,"data":{"name":"csman-cli","version":"0.13.0"}}`、`--help` 输出与 GUI 共用数据目录的说明；`csman.exe` 启动 5 秒保持运行后正常停止。多组件替换 / 回滚 / `.old` 清理 / 自愈只补缺失与残缺组件 / 同版本下载地址由单测用同布局 zip 模拟验证。实网自愈（删 `csman-cli.exe` 后启动下载 GitHub 资产）需等含双组件的 `v0.13.0` Release 资产上传后才会命中，旧 `v0.12.0` 资产早于 CLI 回归且本机下载 GitHub 资产较慢，本轮未实网验证。

- 文档与清理后重新打包（2026-12-24）：`README.md` 重写、`CHANGELOG.md` 顶部 backlog 迁入本文件、`.gitignore` / `build-rust.ps1` 注释清理、删除 `todo-old.md` 后执行 `pwsh -File build-rust.ps1`：产出 `dist\csman-v0.13.0-win64.zip`（10.0 MB / 10,525,507 字节，207 个条目，自检 `csman=True / csman-cli=True`，含 77 个 SVG 图标）；解压后 `csman-cli.exe version --json` → `{"ok":true,"data":{"name":"csman-cli","version":"0.13.0"}}`；`skill --json` 返回统一信封且 `data.content` 含 `name: csman` frontmatter；`skill --dir` 落盘 `<目录>/csman/SKILL.md`（6535 字节）；未知子命令退出码 2 并提示 `csman-cli skill`；`csman.exe` 启动 5 秒保持运行后正常停止。

### 追加：AI Skill 文档 — 已完成

- 新增内置技能文档 `csman/skills/csman/SKILL.md`（YAML frontmatter：`name: csman` + 中文 `description` 触发说明；正文覆盖统一约定、找项目 / 看详情、`run`、`ssh`、`note`、`project`、`secret`、备份恢复与导出导入、安全确认规则）。
- 新增 `src/cli/skill.rs` 与 `skill` 子命令：默认把 SKILL.md 输出到 stdout（`--json` 放 `data.content`）；`--dir <目录>` 写入 `<目录>/csman/SKILL.md`；`--install` 自动选用用户已有的 `~/.trae-cn/skills` / `~/.trae/skills` / `~/.claude/skills`（都没有时按 `~/.trae-cn/skills` 创建）。
- `tests/cli_readonly.rs` 新增 `skill_outputs_and_installs_doc`（文本输出、JSON 信封、`--dir` 落盘内容与输出一致）；用法错误（参数解析失败与运行期 `usage`）和 `--help` 都会提示运行 `csman-cli skill`；`cargo check --all-targets` 零警告，`cargo test` 全过（库单测 34，CLI 集成 `cli_readonly` 6 + `cli_exec` 5 + `cli_write` 7 + `cli_transfer` 4）。

### 追加：国际化 i18n（0.14.0）— 待发布

- 基础设施：新增 `csman/src/i18n.rs`（`t(key)` / `tf(key, &[("name", value)])` 占位符替换 / `set_locale` / `current_locale` / `available_locales`，缺失键回退 `zh-CN` 再回退键名）；每种语言一份扁平 JSON 放在 `assets/locales/<语言标签>.json`（当前 `zh-CN.json` + `en-US.json`，随 `assets/` 一起嵌入发布包）；新增语言只需放一份同格式 JSON，`available_locales` 自动发现。
- 文案集中：约 900 处界面 / 弹窗 / 状态 / 错误 / CLI 人类可读输出抽取为 989 个键（`common.*`、`app.*`、`settings.*`、`dialog.*`、`detail.*`、`sidebar.*`、`menu.*`、`scripts.*`、`actions.*`、`model.*`、`backup.*`、`secrets.*`、`cli.*`、`locale.native_name` 等），`zh-CN` 与原中文逐字一致，`en-US` 同步提供自然英文翻译。数据标识保持原样不翻：YAML 键、图标名、主题名 / Logo 名、终端 id、CLI 子命令 / flag / `error.code` / JSON 信封字段、`ARCHIVE_GROUP="归档"` / `"未分组"` 等哨兵与逻辑比较值；`SKILL.md` 仍为中文，但补充了语言恢复流程。
- 语言切换：`config.yaml` 新增 `language` 字段（缺省 `zh-CN`）；GUI 启动与 CLI 入口（`cli::run_from_env` 解析参数前）读取配置调用 `set_locale`；设置 · 界面页「界面语言」选项自动来自语言包（默认语言放最前），保存后立即 `cx.notify` 重绘并刷新已创建的输入框占位提示；`updater` 组件显示名改为按当前语言实时取。
- 快捷切换与 CLI 自救：侧栏顶部工具区新增 `languages` 图标按钮（悬停提示「切换界面语言」），点击打开 `MenuKind::Language` 下拉列表（按语言本名列出、当前项打勾），选中立即切换写回配置；CLI 新增 `language list` 与 `language set <代码>`（接受标签 / 主标签 / 本名，非法返回 `invalid_language`，写配置保留其它字段，切换后本进程输出即用新语言）；`config::save_language` 为 GUI / CLI 共用写入实现。
- 逻辑解耦：`cli/backup.rs` 的 `backup_failure()` 不再按中文字面前缀归类，改为与 `backup.*` 的当前语言文案比较；`row_actions` 的 `label` / `hint` / 分组标题由静态常量改为运行时取文案；`updater::Component::label` 改为方法（`label_key` 按当前语言取）。
- 主题名称本地化：`ThemePalette` 新增 `localized_names` 与 `display_name()`（按 `i18n::current_locale()` 精确标签 > 语言主标签 > 默认 `name`；`name_zh` / `name_en` / `name_en_US` 等任意 `name_<语言>` 字段由 `ThemeEntry` 的 flatten 额外字段收集并规范化标签，空值与非字符串忽略）；默认 `name` 仍是配置保存、查找、覆盖与别名解析的唯一标识，老主题格式无附加字段自动回退；内置四套主题补 `name_en`（Midnight Blue / Moss Green / Warm Ivory / Bamboo Blue），自定义主题模板补 `name_en` 与说明；设置页主题卡片与主题切换 / 外观切换状态提示改用显示名，切换语言即时生效；单测覆盖精确 / 主标签优先级、空值与非字符串忽略、任意语言回退与旧格式兼容。
- 测试与验证：`i18n::tests::locale_catalogs_stay_in_sync` 校验 zh-CN / en-US 键集合一致、值非空、占位符一致，`default_locale_is_loaded` 校验核心键与本名；`cargo check --all-targets` 零警告；`cargo test` 全过（含 CLI `language list / set` 保留配置、主标签 / 本名解析、非法语言 `invalid_language` 集成测试）；`csman-cli --help` / `project list` / 报错信息在 `language: en-US` 下输出英文、默认输出中文，`error.code` 与退出码不变。
- 后续：README / CHANGELOG 在发布时补 0.14.0 说明；新语言只需贡献 `assets/locales/<code>.json`（键集合与 `zh-CN.json` 保持一致即可）。

### 追加：网络代理支持（0.14.0）— 待发布

- 新增 `csman/src/net.rs`：`agent_builder()` 统一构造带代理的 ureq 客户端（显式关闭 ureq 内置 env 探测），优先级 `config.yaml` 的 `proxy` > 环境变量（`HTTPS_PROXY` / `https_proxy` / `ALL_PROXY` / `all_proxy` / `HTTP_PROXY` / `http_proxy`）> Windows 系统代理（`HKCU\...\Internet Settings` 的 `ProxyEnable` + `ProxyServer`，解析 `http=;https=;socks=` 与单地址两种格式，优先 https 再 http 再 socks）> 直连。
- 配置：`ConfigFile` 新增 `proxy: Option<String>`（`config.yaml` 保存保留未知字段）；值可写代理 URL（规范化 scheme 小写、无 scheme 补 `http://`、`https://` 映射 `http://`、`socks5h://` / `socks://` 映射 `socks5://`）或模式 `none` / `off` / `direct` 强制直连、`env` 只看环境变量、`system` 只看系统代理、`auto` 自动；非法值回退自动；未新增设置页 UI 与语言包文案。
- 接入：`updater::agent()`（检查更新 / 下载 / 组件补齐）、`updater::ping_github()`、`actions/icons.rs::http_agent()`（图标拉取）全部改用 `net::agent_builder()`；`updater` 顶部代理注释同步。
- 跨平台：`#[cfg(windows)]` 才读注册表，非 Windows 系统代理返回 None，由 config / 环境变量决定；`Cargo.toml` 启用 `ureq` 的 `socks-proxy` feature（拉取 `socks` / `heapless` 等依赖，`Cargo.lock` 已更新）。
- 验证：`net` 单测覆盖 URL 规范化、Windows `ProxyServer` 两种格式、配置 / env / 系统代理优先级与强制直连、env 顺序与非法值跳过、UTF-16 注册表字符串解码；`cargo check --all-targets` 零警告；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库单测 42，CLI 集成 5+6+4+8）。本机注册表实际为 `ProxyEnable=1` / `ProxyServer=127.0.0.1:7897`，将自动走系统代理。

### 追加：窗口标题合并介绍（0.14.0）— 已完成

- 系统窗口标题由 `csman` 改为 `csman · <sidebar.tagline>`（中文 `csman · 项目环境管理器`，英文 `csman · Project environment manager`）；侧栏删除标题下方独立的介绍行，标题行补 `pb(10)` 保持与搜索框间距。
- `CsmanApp` 新增 `window: Option<AnyWindowHandle>` 保存主窗口句柄（刷新按钮重建应用状态时保留）；`lib.rs` 新增 `window_title()` / `apply_window_title()`，切换语言与刷新配置后同步更新系统标题栏。
- 验证：`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 42 + CLI 集成 5+6+4+8）。

### 追加：单项目刷新（0.14.0）— 已完成

- 项目右键菜单（`ui/menu.rs`）在「修改项目信息」后新增「刷新项目」（`refresh_project`，`refresh-cw` 图标）；点击走 `CsmanApp::refresh_project(index)`，成功后状态栏提示「已刷新项目：{name}」。
- 数据层：`model/files.rs` 抽出 `load_global_map()` 复用连接表构建，新增 `load_project(name)` / `load_project_in(dir, name)`——只读该目录 `projects.yaml` 里的对应条目、重扫其 justfile、按最新 `connections.yaml` 解析连接；找不到或 `from_entry` 过滤掉时返回 `None`，GUI 提示「未找到项目：{name}」并保留原项目；其它项目、配置、选中项不动。
- i18n：`zh-CN.json` / `en-US.json` 同步新增 `menu.refresh_project`、`menu.status_project_refreshed`、`menu.status_project_not_found` 三条。
- 测试：`model::files::tests::load_project_rescans_only_that_project` 用临时目录验证单项目重读、justfile 新增 recipe 生效、缺失项目返回 None。
- 验证：`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 43 + CLI 集成 5+6+4+8）。

### 追加：源码目录整理（0.14.0）— 已完成

- `src/` 根目录原散落的 10 个共享模块移入 `src/infra/`：`backup`、`bundled`、`i18n`、`icon_names`、`install`、`net`、`path_env`、`secrets`、`updater`、`window_icon`；新增 `src/infra/mod.rs` 统一声明并写明分组（资源与文案 / 平台集成 / 运行维护）。`row_actions.rs` 移入 `src/ui/row_actions.rs`。根目录现在仅剩 `lib.rs`、`main.rs`、`app.rs` 与功能目录（`actions/`、`app/`、`bin/`、`cli/`、`infra/`、`model/`、`theme/`、`ui/`）。
- 全量替换 `crate::<模块>` 为新路径（含 `cli/backup.rs` 分组 use），`lib.rs` 移除根模块声明并更新模块文档，`pub use infra::i18n` 保留 `csman::i18n` 公共路径；`gen_icon_names.ps1` 输出目标同步改为 `csman\src\infra\icon_names.rs`；`CHANGELOG` 内相应路径引用更新。
- 验证：`cargo check --all-targets` 通过；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 43 + CLI 集成 5+6+4+8）。

### 追加：Windows WSL UNC 路径支持（0.14.0）— 已完成

- 新增 `actions/wsl.rs`：解析 `\\wsl.localhost\<发行版>\...`、`\\wsl$\<发行版>\...` 与 `\\?\UNC\...`（兼容 `/` 分隔），提取发行版名与 Linux 路径；`unc_for_explorer()` 去掉 `\\?\` 前缀供资源管理器使用。
- 打开目录（`actions/mod.rs::open_folder`）：Windows 下 UNC 路径不再走 GPUI 后台线程的 `ShellExecuteW`（该路径失败静默），改为直接 `explorer.exe <路径>`，启动失败返回新增文案 `actions.open_folder_failed`。
- 编辑器（`actions/editor.rs`）：VS Code / Cursor / VSCodium 系识别到 WSL UNC 路径时改用 `--remote wsl+<发行版> <Linux 路径>`。
- 终端与脚本（`actions/terminal.rs`）：`to_wsl_path()` 支持 WSL UNC；`wt` 对 WSL 项目改为 `wt wsl.exe -d <发行版> --cd <Linux 路径> bash -lic ...`，`wsl` 终端带上发行版；`cmd` 用 `pushd`、PowerShell / pwsh 用 `Set-Location` 切入 UNC 目录；子进程不再以 WSL UNC 作为 `current_dir`，并修正 `wt` 回退时的新控制台标记。
- 测试：新增 `actions::wsl` 解析 / 资源管理器前缀测试，`terminal.rs` 路径转换与各终端 argv 测试，`editor.rs` VS Code 系识别测试。
- 验证：`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 51 + CLI 集成 5+6+4+8）。

### 追加：AI 助手（0.15.0）— 已完成（待 GUI 实测）

- 新增 `infra/ai.rs`：服务商表（openai / anthropic / gemini / deepseek / kimi / moonshot / ollama，未识别走 OpenAI 兼容协议）、API key 凭据存取（service `csman/_ai`）、genai 流式封装（专用线程 + current_thread tokio + mpsc 回传，UI 丢弃 Receiver 即停）、错误脱敏。
- `config.yaml` 新增 `ai_provider` / `ai_model` / `ai_base_url`（均可缺省）；系统提示词 = 文案 + `cli::skill::SKILL_MD`（`cli/mod.rs` 的 skill 改 `pub(crate)`）。
- GUI：`app/ai.rs` 状态与动作、`ui/ai.rs` 右侧对话面板（流式渲染 / 停止 / 清空）、设置页 AI 卡片（key 输入不回填明文、保存即清空）；`TextInput` 支持 Enter 提交。i18n 双语言同步 31 个键。
- 依赖：`genai 0.7`、`tokio`、`futures-util`。
- macOS 修复（`infra/secrets.rs`）：钥匙串非 ASCII 值被 `security` 交互 stdin 静默 hex 编码 → 统一 `b16:` 前缀编码存储、读取解码、旧条目兼容；`security` 诊断输出污染 `--json` → stdout / stderr 全接管。
- **GUI 保存 Key 卡死（用户实测复现）**：`security -w` 交互提示读 `/dev/tty` 而非 stdin，GUI（无终端输入）调用会永久卡死并弹出到终端。→ macOS 钥匙串读写全面改走 `security-framework` crate（新增 target 依赖，已是传递依赖零成本），不再起 `security` 子进程：无 tty 卡死、无进程列表泄露、无 `--json` 污染；`decode_stored` 保留兼容历史 `b16:` 条目；locale 删 `secrets.security_*` 三条、增 `secrets.keychain_failed`。
- 验证：`cargo check --all-targets` 与 `cargo clippy --all-targets` 零警告；`cargo test` 全过（库 51 含 AI 单测 4 + secrets 编码回环 1，CLI 集成 5+6+8+4）。真实请求流式输出需在 GUI 配好服务商后手测。
- 非 Windows 平台测试隔离：`path_env.rs` / `editor.rs` 的 Windows 专属测试模块整体 `cfg(all(test, windows))`，`updater.rs` / `path_env.rs` 对应纯函数同步加 `#[cfg(windows)]`。
- 侧栏收尾：补打包图标 `assets/icons/svg/sparkles.svg`（AI 按钮此前无 SVG 不显示）；标题行按钮收进小间距簇 + 按钮 28→26 + padding 16→12，修复五按钮溢出 300px 侧栏导致齿轮被裁切。
- 图标补齐：AI 面板缺 `arrow-up` / `circle-stop`（发送 / 停止）与 `eraser`（清空）SVG，一并补入打包图标集；已全量核对代码内写死图标名与打包集一致。
- 面板跳设置：AI 面板顶栏新增齿轮按钮直达「设置 → AI 助手」（`app.rs` 抽出 `open_settings_page(下标)`，`open_settings` 复用）；i18n 双语言补 `ai.panel.settings_hint`。
- 测试连接：设置页 AI 卡片新增「测试连接」按钮——先落盘输入框里的模型 / 地址，再发单条 `ping` 探测（不带 SKILL.md 系统提示，同一流式链路 `probe_once` 聚合回复），结果行显示「连接成功 · 回复截断 60 字」或脱敏错误；`infra/ai.rs` 抽出 `build_client` 供对话 / 探测共用，探测在关设置页时丢弃（Receiver 释放线程收尾）。
- **自定义 Base URL 404（用户实测：TokenHub `…/v1` 连不上，Trae 能连）**：genai 用 `Url::join`（RFC 3986）拼 `chat/completions`，base 无尾斜杠时最后一段 `/v1` 被当作"文件"整体替换 → 请求打到 `…/chat/completions` 而非 `…/v1/chat/completions`。→ `normalize_base_url` 统一补尾斜杠（顺带 trim 首尾空白），`/v1` 与 `/v1/` 均可用；纯函数单测覆盖。
- **AI 回复 Markdown 渲染（用户反馈"** 都原样输出了"）**：`ui/markdown.rs` 补行内解析——`parse_inline`（`**粗体**` / `*斜体*` / `` `代码` ``，未闭合标记原样保留、不做嵌套，同位 `**` 优先）+ `inline_text`（StyledText + `HighlightStyle` 高亮 + `with_font_family_overrides` 等宽），段落 / 列表 / 引用接入（标题保持纯文本）；纯函数配 4 个单测。消息级操作：`AiChat.raw_view: HashSet<usize>` 记原文视图下标，每条 assistant 回复下带「复制 Markdown 原文」+「渲染 / 原语法」切换按钮（code / eye 图标，流式 pending 不带按钮），清空对话时复位。locale 双语言补 `ai.panel.{copy_hint, raw_hint, rendered_hint}`。
- **AI 输入历史回溯（用户反馈"上箭头该输入刚才的消息"）**：`TextInput` 内置聊天历史（`ui/input/mod.rs` 字段 `history / history_pos / history_draft` + `push_history`，仅 `submit_on_enter` 模式生效，多行备忘录编辑不受影响）+ 新动作 `HistoryPrev / HistoryNext` 绑 `up / down` 键（`commands.rs::history_prev / history_next`，下箭头越过最新一条恢复草稿，最多 100 条连续去重）；`app/ai.rs::send_ai_message` 提交时 `push_history`。
- **测试连接结果走 toast（用户反馈）**：`poll_ai_probe` 成败均 `show_toast`（失败横幅自带复制）；页内终态行保留。
- **AI 两栏填反实测修复（用户把 URL 填进模型栏、模型填进地址栏，genai 拿 `deepseek-v4-flash/` 当 URL 报 "relative URL without a base"）**：① `infra/ai.rs::normalize_model_and_base` 保存前自动交换（仅"模型像 URL 地址不像"才换）+ `is_usable_base_url` 拒绝非 http(s) 地址，纯函数各配单测；② 用户 `~/.csman/config.yaml` 两行已手工换回正确位置。locale 双语言补 `settings.ai.bad_base_url`。
- 操作反馈（用户反馈"各种保存没有反馈"，后升级为"做成网页式右上角横幅"）：① 全局 toast 横幅——`state.rs::Toast { id, ok, text, at }`（成功 4s / 失败 8s，最多 4 条挤最旧）+ `app/toast.rs::show_toast / dismiss_toast`（spawn timer 500ms 轮询过期清理，gpui 0.3 无 `request_repaint_after`）+ `ui/toast.rs` 渲染（右上角 absolute 定位，盖在设置页 / 弹窗之上，check / triangle-alert 图标，入场淡入，× 可手动关，失败横幅带复制按钮）；AI 卡片保存 / 清除 / 切服务商 / 复制反馈与空 Key 校验全走 toast，原先的 AI 页内通知（AiNotice）已删除。② 设置面板底部新增状态条（`ui/settings/mod.rs::status_line`，与主窗口状态栏同源 `status` / `error`）——面板是覆盖层挡住主状态栏，command 页 PATH 添加 / 移除等写 `status` 的操作反馈由此承接。locale 双语言补 `settings.ai.key_empty`。
- 验证：`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 54 + CLI 集成 5+6+4+8）。
- 错误一键复制（用户反馈"错误没办法复制"）：补打包图标 `copy.svg`（lucide 1.91.0 本地格式）；AI 面板错误行整行可点复制（`ui/ai.rs::error_line`，hover 加深 `DANGER_HOVER`），设置页 AI 卡片探测失败行右侧复制小按钮（`pages/ai.rs` 复用 `pages::tool`）、失败 toast 横幅自带复制按钮；统一走 `actions::copy_text`，复制后弹 `common.copied` toast（双语言新增）。
- **macOS 钥匙串反复弹授权（用户反馈"每次 cargo run 都要同意"）**：Login 钥匙串按二进制签名记录 ACL，`cargo run` 每次重编译签名都变 → framework 直写的旧条目对每个新构建都弹授权。先调研 Data Protection 钥匙串（`PasswordOptions::use_protected_keychain`），Apple TN3137 证伪：macOS 上其访问组强制要求 entitlement + 描述文件，cargo 产物（ad-hoc 签名）只会 `-34018 errSecMissingEntitlement`，方案不可行。→ 用户选定放宽 ACL：钥匙串读写全部改走 `security` CLI 子进程，条目一律 `-A`（允许所有应用）创建。**端到端冒烟实测两条关键事实**：① framework 直读 `-A` 条目仍被 securityd 拦下弹窗（get 卡 6s 不返回），只有 Apple 签名的 security 工具能静默访问 → get 也走 `find-generic-password -w`，csman 二进制彻底不碰 framework；② `-w` 传非 ASCII 会被工具静默 hex 编码存储（读取无从还原）→ 复活 `b16:` 前缀编码（`encode_stored` 写入编码 + `decode_stored` 读取解码，回环单测覆盖中文/ASCII/换行）。set 对已存在条目先删后写（`security` 不覆盖），存量 framework 旧条目首次访问弹最后一次授权后永久静默；子进程输出全捕获；`security-framework` 依赖连同 macOS target 段一并移除（Cargo.lock 同步）。冒烟全链路静默：非 ASCII 回环、覆盖、删除、缺密钥报错路径均正确。AGENTS.md 钥匙串条目改写为新约定。
- **AI 消息时间戳（用户要求"提问和回答结束的时间"）**：`AiMessage` 新增 `at: Option<i64>`（Unix 毫秒，提问为发送时刻、回答为流结束时刻，流式 pending 不带）；`infra/ai.rs` 补 `now_ms()` / `format_message_time()`（chrono 本地时区 `%H:%M:%S`）并新增 `chrono` 直接依赖（default-features=false + clock，依赖树已有、零编译成本）；`ui/ai.rs` 提问气泡右下角 / 回答动作行灰显 10px 小字。chrono `format()` 需 `Tz::Offset: Display` 约束（E0599）。
- **操作反馈统一走右上角横幅（用户确认"操作结果迁 toast，校验错误留状态栏"）**：约 50 处操作结果反馈从 `self.status =` 切到 `show_toast`——项目 / 连接 / 脚本 / 分组增删改与归档隐藏、运行脚本、SSH / 隧道 / 行内动作（`actions/row.rs` 全分支）、打开目录 / 编辑器 / 网址、主题 / 外观 / 语言切换、终端路径设置、数据目录变更与存储页、确认弹窗（放弃改动也 toast）、弹窗保存（`save_form` 在 shared / script_forms / script_vars 三个消费点统一 Ok→toast + dismiss、Err→状态栏，保存函数不用逐个穿 cx）、备份读取失败、更新 ping 失败。表单校验错误（路径不存在、名称重复、必填缺失、select_project_first 等）保留状态栏原位。约 20 个方法签名补 `cx: &mut Context<Self>`。未新增 i18n 键（全部复用既有文案）。
- 验证：`cargo check --all-targets` 零警告；`cargo fmt`；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 59 含新增 `message_time_formats_hms`，CLI 集成 6+5+8+4）。
- **AI 工具调用（用户要求"AI 能看本地文件、帮我执行命令"，确认选"工具调用全开"）**：`infra/ai_tools.rs` 三工具——`read_file` / `list_dir` 只读直执行，`run_command` 经系统 shell（unix `sh -c` / windows `cmd /C`）确认后才跑；JSON Schema 定义 + 描述走 i18n；cwd 取当前选中项目路径（未选中回退 `~`），相对路径按 cwd 解析；模型侧 64K / 展示侧 4K 截断、目录 500 条、命令 120s 超时（try_wait 轮询）、8KB 采样含 NUL 即拒绝二进制；`ToolOutcome { content, display }` 分模型回传与界面展示。`infra/ai.rs::chat_loop` 工具循环：`ChatOptions { capture_content, capture_tool_calls }` → 有工具调用则执行（run_command 先发 `AiEvent::Confirm` 并阻塞 `decision_rx.recv()` 等用户决定，Allow 执行 / Deny 拒绝 / 通道断开收尾）→ `ToolResponse::from_tool_call` 回灌 + captured_content 原样回灌保持上下文 → 再流一轮，12 轮上限后不再带 tools 逼文字收尾；`spawn_chat` 多返回 `ChatHandle.decisions: Sender<AiDecision>`。GUI：`AiRole::Tool` 消息只进界面（`build_messages` 跳过）、`ui/ai.rs::tool_block` 终端样式块（terminal 图标 + 等宽命令头 + 输出段）；确认复用 `ConfirmKind::AiRunCommand` 弹窗（`app.ai_confirm_command` 存命令，Allow → `allow_ai_tool`，取消 / 遮罩 / × / 停止 → `deny_ai_tool`），`data_ops::apply_confirm` 分发。locale 双语言补 16 键（`ai.system_prompt_tools`、`ai.tool.*` 14 条、`dialog.confirm.ai_run`）。genai 细节：`Tool::new(name).with_description().with_schema(json!)`、流事件 `ToolCallChunk`、`exec_chat_stream` 第三参传 `Option<&ChatOptions>`、`ModelIden` 需 clone 进循环、模块不能当值用（`use ... as tools`）。
- **输入框软换行（用户反馈"超过长度没换行，到虚空里面去了"）**：自绘 `TextElement` 从 `shape_line`（永不换行）改 `shape_text`（gpui 0.3 `Window::shape_text(text, font_size, &runs, wrap_width, line_clamp)`，多行输入按元素宽度软换行，单行输入传 `None` 不变）；每逻辑行一个 `WrappedLine`，行顶 y 按 wrap_boundaries 累加（新增 `last_line_y`）；光标 / 选区 / 点击 / IME 全换 wrap-aware 坐标——`position_for_index`（行内 y = 换行段序号 × 行高）画光标与逐段选区高亮，`closest_index_for_position` 做鼠标命中（`line_for_y` 把局部 y 折算进逻辑行与行内偏移）；run 从按行切改为全文 `text_runs`（覆盖含 `\n` 全部字节，`shape_text` 逐行消费）。AI 聊天输入框、备忘录编辑等所有多行输入同时受益。
- 修正测试：`messages_skip_tool_records` 断言少算提问消息（system + user + assistant + 提问 = 4，非 3），并补角色断言；`ToolOutcome` 删除未读字段 `ok`（dead_code 警告），相关测试改按行数 / 内容断言。
- 验证：`cargo check --all-targets` 零警告；`cargo fmt`；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 72 含 ai_tools 12，CLI 集成 5+6+4+8）。
- **toast 按级别配色（用户反馈"颜色和普通背景一样、想按图标区分正确错误信息"）**：`Toast.ok: bool` 改 `ToastKind { Ok, Info, Err }`（`show_toast(bool)` 签名不动、60+ 调用点零改动，映射 Ok/Err；新增 `show_info_toast`，`ui/menu.rs` 的"未接入功能"提示改走 info）；`ui/toast.rs` 按级别取色——Ok 绿（`ADD`/`ADD_SOFT` 底 + `alpha(ADD, 0.55)` 描边 + `check` 图标）、Info 蓝（`ACCENT`/`SELECTED` 底 + `info` 图标）、Err 红（`DANGER`/`DANGER_SOFT` 底 + `triangle-alert` 图标）；图标着色走新增 `widgets::icon_tinted`（svg 用 `text_color` 上色，`info.svg` 已在内嵌资源集）。
- **切语言后 AI 占位提示不更新（用户反馈）**：`TextInput` 的 placeholder 是创建时快照，`apply_language` 此前只刷新搜索 / 备忘录 / 设置搜索四处，漏了 AI 面板输入框与设置页 AI 卡片三个输入框——补齐四处 `set_placeholder` 刷新（`AiSettingsInputs` 无 Clone，用 `as_ref()` 借用后 `Entity::update`）。对话历史里的文案（AI 回答、工具输出、错误快照）是数据记录，不随语言切换重译，属预期行为。
- **主界面布局宽度可调（用户要求"侧栏 / AI 面板宽度可调，AI 不侵入中间区"）**：`ui/mod.rs` 新增 `resizer(PaneTarget)` 分隔条（6px、`CursorStyle::ResizeLeftRight`、悬停变色）插在侧栏 / 详情 / AI 面板之间；拖拽状态 `PaneDrag { target, origin_x, origin_width }` 存 `app.pane_drag`，`on_mouse_down` 在分隔条上起拖，`on_mouse_move` / `on_mouse_up` / `on_mouse_up_out` 挂整个根容器（6px 分隔条上 move 事件跟不住，根容器全窗口覆盖才全程跟踪；gpui 0.3 `window.on_mouse_event` 是 paint 期 API，render 阶段不能用，故走元素监听）。宽度 `sidebar_width` / `ai_width` 存 app 状态 + `config.layout_sidebar_width` / `layout_ai_width`（Option<f32> 缺省兼容，`set_number` 序列化，松开时 `persist_config`）；拖拽 / 渲染双 clamp（SIDEBAR 220–560、AI 300–720、视口减另两侧保详情区 ≥ 420，AI 面板永不挤压中间区）；`Pixels` 字段私有，转 f32 用 `f32::from()`。`sidebar::render` / `ai::render` 改名 `render_with_width`（显式宽度入参），AI 用户气泡 `max_w` 改按 `app.ai_width - 64` 动态算。
- **AI 空状态图案居中（用户反馈"中间的图案没有居中"）**：原 `empty_state` 只有 `items_center` + `pt(64)`（偏上、未撑满），改为 `w_full + flex_1 + justify_center`——图案与提示文案在消息区正中（水平垂直都居中）；sparkles 图形本身在 24 网格居中，无需改 svg。
- **AI 多会话 + Agent / Chat 模式（用户要求"橡皮擦不要了，换成选择对话和新建对话，学 Trae；发送箭头放框里，可选 Agent 或 Chat，Chat 只读不执行"）**：
  - 数据层 `model/ai_sessions.rs`：`ai_sessions.yaml` 存 `AiSessionsFile { next_id, sessions[] }`，会话记录带 `mode`（"agent"/"chat"，读取归一）；写盘走 `lock_writes()` + `write::write_value` 原子替换（超出 50 会话 / 单会话 200 条消息、单条 2 万字符截断，保留最新）；`AiMessageRecord` 与 `AiMessage` 双向转换（user / assistant / tool）。导出函数按 crate 惯例命名 `load_ai_sessions` / `save_ai_sessions` / `new_session_record`（避免泛型名 `load` / `save` 污染 model 命名空间）。
  - `infra/ai.rs`：新增 `AiMode { Agent, Chat }`（`as_str` / `from_str`，未知值回退 Agent，配单测）全链路穿参——`system_prompt(mode)` Chat 模式省略工具说明段；`chat_loop` 按模式决定 `capture_tool_calls` 与是否 `with_tools`（Chat 完全不带工具，自然只给思路）。
  - `app/ai.rs`：会话 CRUD（新建 / 切换 / 删除 / 换模式，busy 期间一律给 `ai.panel.busy_hint` info toast 拒绝）；每条消息落盘即写文件（发送落 user、flush 落 assistant、工具事件落 tool、Done 落最终回复），标题取首条提问前 24 字；`ensure_ai_panel` 从活动会话载入历史（含工具记录），占位提示按模式选键；语言切换经 `refresh_ai_input_placeholder` 同步。`app.rs::load()` 读会话文件并选最近更新的为活动会话。
  - `ui/ai.rs`：顶栏 eraser 移除，换「会话列表」（message-square，`on_mouse_down` 开 `MenuKind::AiSessions`）+「新建对话」（plus）；输入区改 Trae 式卡片容器（外层统一绘框 + `TextInput::set_bare(true)` 无框模式），框内底部一行：左模式 pill（sparkles / message-square 图标 + 模式名 + chevron-down，开 `MenuKind::AiMode` 切换，悬停提示模式说明）、右发送 / 停止按钮。
  - `ui/menu.rs`：`Item` 加 `id_num: i64` 携带会话 id；`MenuKind::AiSessions` 按最近更新倒序、当前会话打勾、空标题回退「新对话」，行尾 × 删除按钮 `stop_propagation` 不冒泡触发切换、走 `ConfirmKind::AiDeleteSession` 确认弹窗；`MenuKind::AiMode` 两项打勾切换。
  - 空会话去重（用户反馈"连点新建会堆很多空对话框"）：`new_ai_session` 三段式——当前已是空会话直接不动；列表里有遗留空会话则复用最新的一个（模式改成当前模式、`updated_at` 置顶）；都没有才真正新建，任意时刻至多存在一个空对话。
  - **IME 越界崩溃修复（用户实测：中文输入法打字即闪退，`src/ui/input/handler.rs:93 start byte index 13 is out of bounds for string of length 12`）**：根因是 `replace_and_mark_text_in_range` 里新选区映射写错——`new_range.end + range.end`（应为 `range.start + new_range.end`），macOS IME 每次预编辑更新（带 `new_selected_range_utf16`）都把 `selected_range` 推到内容之外，下一次 `replace_text_in_range`（提交候选词）拿越界区间切片直接 panic。修复：① 新选区按"新文本内 utf16 偏移"经 `utf16_byte_offset(new_text, …)` 映射到字节、基于替换起点 `range.start`；② 新增 `resolve_replace_range` 统一解析 IME 区间并把 start / end 夹到合法字符边界（`clamp_boundary`），utf16 换算 / marked / selected 三种来源一视同仁；③ `set_content`（发送清空、历史回溯）同步清 `marked_range`。`handler.rs` 补 2 个纯函数单测（utf16 映射边界、夹取边界）。
  - locale 双语言：删 `ai.panel.clear_hint`，补 `ai.panel.{busy_hint, sessions_hint, new_hint, new_session, mode_agent, mode_agent_hint, mode_chat, mode_chat_hint, input_placeholder_chat}` 与 `dialog.confirm.ai_delete_session`（带 `{name}` 占位）共 10 键。
  - 验证：`cargo check --all-targets` 零警告；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 78 含 ai_sessions 3 + ai_mode 单测 + 输入边界 2，CLI 集成 5+6+4+8）。多会话切换、模式切换、Chat 模式不带工具与中文输入法打字需 GUI 手测确认。
- **AI 触发工具调用后对话中断排查（用户反馈"问 pkm 项目帮我介绍一下 → 调用工具 → 对话就中断"，按用户指示写模拟测试复现全链路）**：静态排查逐层过测：① 读 genai 0.7.7 源码确认 `StreamEnd.captured_content` 构造时就把说明文字与 tool calls 合并进同一 `MessageContent`，原回灌写法并未丢失 tool_calls，此前主怀疑排除；② 渲染截断 / YAML 写盘 / 确认弹窗 / 会话加载均无 panic 点。**真 bug：请求里问题重复发送两遍**——`app/ai.rs::send_ai_message` 先把提问 push 进会话再克隆 history，而 `build_messages` 又单独追加一次 question，每条请求出现连续两条相同 user 消息（浪费上下文，也可能诱发模型 / 网关异常行为）；修复为先克隆再 push。顺带把工具轮回灌抽成纯函数 `infra/ai.rs::push_tool_round`（先执行全部工具收集 outcomes，再统一回灌，事件顺序与消息顺序一致）。
- 新增 5 个模拟测试（78→83）：`build_messages_appends_question_exactly_once`（question 只进请求一次）；`tool_round_refeed_keeps_calls_with_responses` / `tool_round_refeed_without_text_still_carries_calls`（回灌后 assistant 带 tool_calls、tool 消息 call_id 一一对应，`ChatRequest` 可完整 JSON 序列化——OpenAI 兼容接口线格式的序列前提）；`pkm_project_scenario_tools_run_clean`（临时目录造 pkm 项目，中文路径 / 内容 + 失败命令 `csman-cli --version`，list_dir / read_file / run_shell 全链路不 panic）；`sessions_yaml_round_trips_tool_messages`（tool 消息落盘 round-trip role 不漂移）。测试全过，未复现崩溃——工具层与回灌序列干净，剩余疑点收窄到真实网关侧（tencentmaas / deepseek-v4.1-flash 对请求形态的特定行为）或重复提问诱发的模型行为，待 GUI 复测确认。
- 验证：`cargo check --all-targets` 零警告；`cargo fmt`；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 83，CLI 集成 5+6+4+8）。
- **对话中断真根因：确认通道 Sender 被 take 丢弃（用户复测"没办法点新建了，目前的对话也没办法删除"后定位）**：`allow_ai_tool` / `deny_ai_tool` 里 `chat.decision.take()` 把 Sender 移走即丢——第一次确认正常，同一轮对话模型第二次调用 `run_command` 再弹确认时点允许 / 取消都无处可发，AI 线程永远阻塞在 `decision_rx.recv()`，`busy` 卡死 true：表现即"调用工具后对话中断"，且忙碌保护连带新建 / 删除 / 切换会话与换模式全被拒（菜单 × 能弹确认框，但确认后 busy 守卫拦下删除）。修复：`as_ref()` 保留通道（`Sender::send` 只需 `&self`），停止 / 关面板时才 `decision = None` 丢弃让线程收尾。此前"pkm 介绍"场景恰好两次命令调用（`csman-cli --version` 失败 → 再试一条）触发。GUI 层逻辑无 gpui 测试支持，靠手测验证：一次对话连续两次命令确认均可放行 / 拒绝、确认后可正常新建删除会话。

- **run_command 只读白名单免确认（用户反馈"各种命令都要手动确认，ls 啥的竟然需要手动同意，不需要写的随便看就好"）**：`infra/ai_tools.rs` 新增 `is_readonly_shell_command` 纯函数——引号感知切 shell 顶层段（引号内 | ; & 不分段、2>&1 的 & 是 fd 复制不算后台分隔），每段按 token 判定：整条命令全部落在只读白名单才免确认。白名单：unix 查询类（ls / cat / head / tail / grep / rg / find / tree / fd / du / df / wc / diff / ps / lsof / jq / sort 等）+ git 只读子命令（status / log / diff / show / rev-parse / blame / stash list 等，branch / tag / config / remote 有写形态不放行）+ csman-cli 查询子命令（version / help / skill / doctor / project list|show / note list|show / language list / backup info）+ windows cmd 只读内置（dir / type / where / tasklist / findstr / ver / vol）。保守回退弹窗：重定向写普通文件（2>&1 / /dev/null 视为无害）、$() / 反引号 / 进程替换、sudo 前缀、find -exec / -delete 类参数、fd --exec、sort -o、未知命令。`ai.rs::execute_tool` 白名单命中直接执行跳过确认通道；locale 双语更新 `ai.tool.run_command_desc` 与 `ai.system_prompt_tools` 说明规则。新增 2 个白名单测试（26 例免确认 + 29 例需确认）。
- 验证：`cargo check --all-targets` 零警告；`cargo fmt`；`cargo clippy --all-targets` 零警告；`cargo test` 全过（库 85，CLI 集成 5+6+4+8）。
- **工具输出块折叠（用户反馈"命令返回的输出完全展开不好，输出完了就缩起，只有正在输出的展开，可以选择打开"）**：`AiMessage` 增加内存视图字段 `expanded`（不进会话记录，`AiMessageRecord` 转换时不携带，重启恢复一律收起）；工具块到达时展开，随后任一事件（新工具块 / 确认弹窗 / 完成 / 失败 / 新提问）先收起全部旧工具块；`ui/ai.rs::tool_block` 收起态只渲染命令头 + chevron-right，展开态渲染全文 + chevron-down，头部可点击（hover 反馈 + cursor_pointer）调用新增 `toggle_ai_tool_block` 切换。GUI 层逻辑无 gpui 测试支持，展开 / 收起交互靠手测。
- **0.15.0 发布（2026-12-26）**：版本标题转正 `## [0.15.0] - 2026-12-26 - AI 助手`，AGENTS.md 进度速览更新为已发布；版本号四处核对一致（Cargo.toml / Cargo.lock csman 包 / APP_VERSION / CHANGELOG 标题与底部链接）；commit 后打 annotated tag `v0.15.0` 并推送，release 打包上传由用户自行完成。

### 追加：AI 只读白名单敏感文件保护（0.15.1）— 已完成

- 需求：只读白名单里的查看命令若读取 `.env*`、私钥、凭据 / token 等敏感文件，不再免确认执行，改为弹出现有命令确认弹窗让用户决定。
- `infra/ai_tools.rs`：新增纯函数 `token_touches_sensitive_path` / `is_sensitive_fragment` 与规则表（敏感目录 `.ssh` / `.aws` / `.gnupg` / `.kube` / `.docker` / `.azure`；`.env*` / `*.env` / `*.env.*`；私钥与证书库 `.pem` / `.key` / `.p12` / `.pfx` / `.ppk` / `.jks` / `.keystore` / `.kdbx` / `.p8`、`id_rsa*` 等；`.npmrc` / `.netrc` / `.git-credentials` / `credentials.json` / `secrets.*` / `*_token(.txt|.json)` 等；点文件通配 `.*`）。`segment_is_readonly` 在命令白名单匹配前扫描参数，命中直接返回 false，复用既有确认通道；`echo` / `printf` 等非文件命令不检查，避免 `echo .env` 误弹。
- 支持引号、反斜杠与 Windows 盘符 / `%USERPROFILE%`、`=` 参数、`:`（`git show HEAD:.env`）、逗号分隔等写法；`grep -rn token src/`、`cat src/token.rs`、`cat src/credentials.rs`、`cat docs/environment.md` 不误伤。
- locale 双语同步更新 `ai.tool.run_command_desc` 与 `ai.system_prompt_tools`，说明敏感文件命令会弹窗确认。
- 测试：新增 2 个单测（40 个敏感命令全部要求确认，10 个普通只读命令保持免确认）；`cargo test --lib ai_tools` 13 项全过。
- 待办 / 未覆盖：`read_file` 直接读敏感文件尚未接入确认弹窗，项目外路径沙箱、`run_shell` 管道并发读取与停止取消仍待后续处理。
- 验证：`cargo clippy --manifest-path csman/Cargo.toml --all-targets --message-format=short` 零警告；`cargo test --manifest-path csman/Cargo.toml` 全过（库 87 + CLI 集成 5+6+4+8）。

### 追加：AI 多套接口配置（0.15.1）— 已完成（待 GUI 实测）

- 需求：AI 助手支持像 Trae 一样新建多套服务商 / 模型 / 地址 / API Key 配置，随时切换当前使用的配置。
- 数据：`model/config.rs` 新增 `AiProfile`、`ConfigFile.ai_profiles` / `ai_active_profile`；无 `ai_profiles` 的旧配置自动把旧 `ai_provider` / `ai_base_url` / `ai_model` 合成 `id = default` 的一套配置，保存时旧字段继续同步为当前配置；`normalize_ai_profiles` 补齐 / 去重 id、裁剪空白与空字段。
- 凭据：API Key 按配置 id 隔离存系统凭据库（默认配置沿用 `api-key`，其余 `api-key-<id>`），删除配置时同步清除对应 Key；`AiConfig` 带 `profile_id`，`spawn_chat` / `spawn_probe` 读取当前配置 Key。
- 交互：`app/ai.rs` 新增配置切换 / 新建 / 删除 / 服务商更新与配置名保存；设置页新增配置列表 chips、新建 / 删除（确认弹窗，至少保留一套）与配置名称输入；AI 面板输入栏左下新增当前配置切换 pill（`MenuKind::AiProfiles` 菜单）；切换 / 新建 / 删除后清空设置页输入缓存并重置探测状态。
- 文案：中英 locale 同步新增配置相关文案，并补齐既有 `dialog.confirm.ai_delete_session` 缺失键。
- 文档：按用户要求精简 `CHANGELOG.md` 的 0.15.1 条目（已发布的 0.15.0 历史保持原样），`AGENTS.md` 补充 CHANGELOG 保持简短约定。
- 测试：`model/config.rs` 新增 4 项（旧配置兼容迁移、归一化去重、active 回退与保持、序列化空字段清理）；`infra/ai.rs` 新增 key id 隔离测试。
- 版本：`csman/Cargo.toml`、`csman/Cargo.lock` 的 `csman` 包、`theme/mod.rs::APP_VERSION`、`CHANGELOG.md` 标题与底部链接统一升到 `0.15.1`。
- 验证：`cargo check --manifest-path csman/Cargo.toml --all-targets` 通过；`cargo test --manifest-path csman/Cargo.toml` 全过（库 92 + CLI 集成 5+6+4+8）；`cargo clippy --manifest-path csman/Cargo.toml --all-targets --message-format=short` 零警告。
- 待手动 GUI 复测：新建 / 切换 / 删除配置、各配置 Key 隔离与旧单配置兼容、面板 pill 切换及删除确认弹窗。

### 追加：CLI 设置 / 分组 / 资源命令与 AI 直调（0.15.1）— 已完成（待 GUI 实测）

- 需求：给 Skill / AI 更多 CLI 接口（如直接改语言），并解决内置 AI 遇到 csman 自身设置或资料时翻源码、手改 YAML 的问题；设置类 CLI、项目资源 CRUD、修 AI 乱搜上下文全选。范围上覆盖原「排除」里外观偏好与外围资源 CRUD 的部分能力，其余（拖拽 / 图标 / 安装更新 / 隐藏状态等）仍留在 GUI。
- 设置：`cli/args.rs` 新增 `setting list`、`setting set <key> <value> [--dry-run]`，键支持 `language` / `appearance` / `theme` / `proxy` / `editor` / `terminal`（值 `default` 或空串重置）；实现复用 `model::config` 保存函数，主题校验与当前外观模式匹配，代理由 `infra::net::valid_proxy_setting` 校验。
- 分组：新增 `group list`（含计数、折叠 / 隐藏标记与归档统计）、`group add`、`group rename`、`group remove`（需 `--yes`，归档组不可删）；复用 `model::config` 的分组写层。
- 资源：新增 `resource list / add / edit / remove`，覆盖 `connection` / `database` / `site` / `tunnel` / `open` / `script`；`--fields` 形式逐项传字段，`add` / `edit` 支持 `--dry-run`，`remove` 需 `--yes`；改名会迁移项目内引用与对应凭据，`open` 默认项与脚本 YAML 同步维护。
- 连接密码：`secret get / set / remove` 支持 `--connection <名称>`（与 `--project` / `--key` 冲突），`set` 值走 stdin（`--value-stdin`），`remove` 需 `--yes`；仍为连接密码唯一系统凭据库通道，不落 YAML / 日志 / 测试夹具。
- AI 与 Skill：`infra/ai_tools.rs` 只读白名单纳入 `setting list`、`group list`、`resource list`；locale 的 `ai.system_prompt` / `ai.system_prompt_tools` 明确涉及 csman 自身设置与资料直接调用 `csman-cli`，不要搜索源码或手改 `~/.csman` YAML；`csman/skills/csman/SKILL.md` 补充设置、分组、资源、连接密码章节。
- 文档与文案：`CHANGELOG.md` 在 0.15.1 下补简短用户可见条目；中英 locale 同步补齐约 88 个新键（`locale_catalogs_stay_in_sync` 通过）。
- 测试：`tests/cli_write.rs` 新增 4 项集成测试（setting 读改与校验、group 往返、resource 各类型与改名 / 删除、连接密码读写删），并使用临时 `CSMAN_HOME`、Drop 时清理创建过的连接密码。
- 验证：`cargo test --test cli_write` 12 项全过；`cargo check --all-targets` 通过；全量 `cargo test` 通过；`cargo clippy --all-targets` 零警告。
- 实测反馈修复（切语言时 AI 乱跑 `pwd` / `ls` / `git status`）：定位到 PATH 命中了已安装的 0.15.0 旧版 `D:\program\csman\csman-cli.exe`（没有 `setting` 子命令），内置 AI 调用 `csman-cli setting ...` 失败后开始探查环境。`infra/ai_tools.rs::run_shell` 现在把与 GUI 同目录的 `csman-cli` 所在目录前置到子 shell 的 `PATH`，保证与 GUI 同版本；提示词与 SKILL 进一步明确切语言直接 `csman-cli setting set language <代码>`，首条工具调用不得是 `pwd` / `ls` / `git status` / `find` 等探查命令，同一轮只发一条命令。新增 `sibling_cli_dir_is_prepended_to_path` 单元测试（全量单测 93 项通过）。
- 待手动复测：新构建 GUI / 已启动 AI 会话读取新 SKILL 与提示词后的表现、切语言是否一步到位、GUI 重启后语言与外观设置生效、真实系统凭据库写入并删除连接密码。
- 提示：用户侧已安装的 Skill 需重新执行 `csman-cli skill --install` 才会同步到 `SKILL.md` 新章节。

### 追加：AI 对话复制可靠性与失败提示（0.15.1）— 已完成

- 现象：用户反馈 AI 对话复制「并不是真的复制」，切到原语法视图后复制结果只有前几行，怀疑 ``` 代码围栏导致复制提前结束。
- 排查：`ui/ai.rs::assistant_actions` 复制始终取完整 `message.content`，与渲染 / 原语法视图无关；`render_markdown` 与 `raw_source` 仅展示，不参与复制；`app/ai.rs` 流式追加、落盘与 `model/ai_sessions.rs` 均未按代码围栏截断。用隔离数据目录（临时 `USERPROFILE` / `CSMAN_HOME`）构造含多个 ``` 围栏的短会话，以及 6260 字符、40 个 bash 代码块的长会话，分别在实际 GUI 的渲染视图与原语法视图点击复制，剪贴板均得到完整全文（含围栏后的段落与结尾标记），未能复现复制被 ``` 截断。
- 根因（真实缺陷）：GPUI Windows 写剪贴板在 `OpenClipboard` 失败（被其他程序临时占用）时只记日志后静默返回，`actions::copy_text` 也无回执，界面仍弹「已复制」——用户粘贴到的是旧剪贴板内容，可能只有此前复制过的前几行，表现为「不是真的复制」；另外复制按钮与视图切换按钮相邻，提示语「复制 Markdown 原文」不够直观，容易混淆。
- 修复：`actions::copy_text` 改为写入后读回校验并在失败时重试（Windows 最多 4 次、间隔 8ms，比对前按 GPUI 规则归一化 NUL / CRLF），仍失败返回 `false`；`ui/ai.rs` 的消息复制与错误行复制按成功 / 失败分别提示 `common.copied` / 新增的 `ai.panel.copy_failed`；中英 locale 同步新增失败文案，并把复制提示改为「复制完整回答（Markdown 原文）」；非 Windows 平台保持原直接写入行为。
- 测试：`actions/mod.rs` 新增 4 项纯逻辑单测（换行 / NUL 归一化、围栏后内容被截断时校验拒绝、重试后成功、全部失败返回失败且重试次数正确）。
- 验证：`cargo check --all-targets` 通过；`cargo test` 全过（单元 97 项 + CLI 集成 5 / 6 / 4 / 12 项）；`cargo clippy --all-targets` 零警告。
- 待手动复测：真实复制含 ``` 的长回答并粘贴到外部应用；剪贴板被占用时是否自动重试或明确提示失败；多段 Agent 回答需分别确认点击的是最终回答下方的复制按钮。

### 追加：AI 多轮工具调用丢失上下文修复（0.15.2）— 已完成

- 现象：用户让内置 AI 执行 `csman-cli setting set language zh-CN`，命令已成功返回 `已把设置 language 改为 zh-CN`，但模型随后继续 `list_dir` / `which` / 读 `README.md`、`justfile`，最终只总结仓库并称「你这条消息里没有具体任务或问题」；追问时模型称上下文里没有工具调用与返回记录。
- 根因（确认）：`infra/ai.rs::chat_loop` 每轮用 `ChatRequest::new(std::mem::take(&mut messages))` 发请求，messages 被搬空；`push_tool_round` 只把**本轮** assistant + tool 结果塞回空列表，下一轮请求只剩刚执行的这一轮工具调用与结果——system 提示、用户原始提问、更早轮次的命令与输出全部丢失。对照会话时间线可逐轮复现：第 1 轮看到提问 → 调 setting；第 2 轮只剩 setting 结果、无提问 → 开始乱探查；后续轮连 setting 结果也丢了 → 只总结最后一轮读到的 README/justfile 并误判「没有具体任务」。另 `build_messages` 重建新一轮历史时直接跳过 Tool 记录，跨轮追问完全看不到上一轮执行过的命令与输出。
- 修复：新增 `build_round_request`，每轮基于完整 `messages` 克隆组装请求（保留 system、用户提问与所有已回灌工具轮），不再 `take` 搬空；`build_messages` 把历史工具记录带标签并入相邻 assistant 上下文并合并相邻同角色消息（旧记录无 call_id，不能直接发 `role: tool`），跨轮追问可引用真实命令与输出；中英 locale 同步新增 `ai.history.tool_record_label`。
- 测试：新增 `tool_rounds_keep_system_user_and_earlier_results`（第二 / 三轮请求序列化后均含系统提示、原始提问与前几轮调用及结果）、`messages_fold_tool_records_into_assistant_context`（历史工具记录保留、同角色合并、不出现孤立 tool 消息）；原 `messages_skip_tool_records` 已按新行为改写。
- 验证：`cargo check --all-targets` 通过；`cargo test` 全过（单元 98 项 + CLI 集成 5 / 6 / 4 / 12 项）；`cargo clippy --all-targets` 零警告。
- 待手动复测：重新构建后让内置 AI 切语言，确认第一条 `csman-cli` 执行后直接汇报结果、不再乱翻仓库；追问「你刚才执行了什么」能否复述命令与输出。
- 版本：`v0.15.1` 标签对应 `01d8f36`；本次修复归入 `0.15.2`，已同步把 `csman/Cargo.toml`、`csman/Cargo.lock` 的 `csman` 包、`theme/mod.rs::APP_VERSION`、`CHANGELOG.md` 标题与底部链接升到 `0.15.2`，`AGENTS.md` 进度速览补 0.15.2 开发中；本次改动尚未提交。

### 追加：UI 小优化（0.15.2）— 已完成

- 侧边栏默认宽度 `300 → 260`（窄宽度时隐藏标题行版本胶囊，避免五枚按钮挤出侧栏）；`ui/mod.rs` 宽度计算计入 6px 分隔条与 AI 展开状态，默认窗口下展开 AI 面板不再超出视口被裁切。
- AI 对话：用户消息气泡下方新增复制按钮（复制原文）；工具调用块标题行新增复制命令按钮，shell 命令去掉展示用 `$ ` 前缀，点击复制不触发折叠；中英 locale 同步新增 `ai.panel.copy_user_hint`、`ai.panel.copy_command_hint`。
- 测试：新增 `tool_command_strips_shell_prompt_prefix`（`$ ` 前缀剥离、非 shell 标题保持原样）；`cargo check --all-targets` 通过，`cargo test` 全过（单元 99 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：默认 260 侧边栏标题行按钮是否完整、拖宽到 300 版本胶囊恢复；展开右侧 AI 面板是否完整不被裁切；AI 对话里用户消息复制与工具块命令复制（点击不误触折叠）。

### 追加：AI 删除当前会话未清屏修复（0.15.2）— 已完成

- 现象：删除当前 AI 会话（尤其只剩一个会话时）后，新空会话虽然已创建，但聊天区域仍保留被删会话的旧消息。
- 根因：`app/ai.rs::delete_ai_session` 全删光分支调用 `ensure_ai_session` 后没有调用 `reset_ai_chat_view`；旧代码只在「切到其它已有会话」分支清屏，导致 `ai_chat.messages` 残留。另切会话后输入框模式占位提示未刷新，删光新建默认回到 Agent 模式而非沿用删除前模式。
- 修复：删除活动会话后统一调用 `reset_ai_chat_view`（清消息 / pending / error / 原文视图）；全删光新建空会话时沿用删除前模式；`delete_ai_session` 与 `switch_ai_session` 刷新输入框占位提示。抽出 `active_after_session_delete` 纯函数选择下一活动会话（其它会话最近更新优先，全删返回 0 触发新建）。
- 测试：新增 `active_after_delete_switches_to_latest_remaining`、`active_after_delete_is_zero_when_all_removed`；`cargo check --all-targets` 通过，`cargo test` 全过（单元 101 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：删除当前唯一会话后应立即出现空的新对话且聊天区无旧消息；Chat 模式删除后新会话仍为 Chat；多个会话时删除当前会话应切到最近会话并清空旧视图。

### 追加：工具输出复制与连续工具分组（0.15.2）— 已完成

- 工具输出复制：`ui/ai.rs::tool_block` 展开区底部增加复制输出小按钮（仅复制输出正文，不重复命令；点击阻止冒泡不误触折叠），提示文案 `ai.panel.copy_output_hint`（中英同步）。
- 连续工具分组：`body()` 改为按连续 `AiRole::Tool` 消息切组；仅单条保持独立工具块，连续 ≥2 条用 `tool_group` 组头显示「已执行 N 步」（`ai.panel.tool_group_summary`），点击整组展开/收起；子块保留各自折叠态、命令复制与输出复制。
- 默认状态：请求进行中且尚未开始输出回答的末尾工具组默认展开，结束后（开始输出/请求结束/历史会话）默认收起；用户手动开关写入 `AiChat.tool_group_open` 覆盖，切换会话或新建会话时清空。
- 测试：新增 `consecutive_tool_messages_form_one_run`、`running_tail_group_opens_and_finished_group_collapses`；`cargo check --all-targets` 通过，`cargo test` 全过（单元 103 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：连续命令执行过程中组默认展开、回答开始输出后整组收起；点击组头可整组展开/收起且不影响子块状态；展开工具块后输出复制正常且不误触折叠。

### 追加：提问快捷跳转点与回到底部按钮（0.15.2）— 已完成

- 提问跳转点：`ui/ai.rs` 消息区右侧边缘固定一列小点，只取最近 20 条用户提问（`collect_user_jumps` 计算其在滚动区直接子元素中的下标，错误行占一位、连续工具组只占一位）；悬停显示问题预览气泡（`question_preview` 折叠空白并截断到 80 字），点击通过 `ScrollHandle::scroll_to_top_of_item` 跳到对应提问。
- 回到底部：消息区底部居中浮动圆形按钮（有消息时显示，避开右下角消息操作按钮与小点），点击 `ScrollHandle::scroll_to_bottom`；`AiChat` 新增 `scroll: ScrollHandle` 与 `question_hover: Option<usize>`，切换 / 新建 / 删除会话时清空悬停状态并把滚动位置归零。
- 文案：中英同步新增 `ai.panel.scroll_bottom_hint`。
- 测试：新增 `question_preview_collapses_whitespace_and_truncates`、`user_jumps_map_to_scroll_child_indices`、`user_jumps_keep_only_latest_twenty_questions`；`cargo check --all-targets` 通过，`cargo test` 全过（单元 106 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：右侧小点数量随提问变化且最多 20 个，悬停气泡文案完整可读、点击准确滚到对应提问；底部居中「回到底部」按钮滚动生效且不再与 Markdown / 预览切换按钮重合；切换会话后滚动位置与悬停状态正常重置。

### 追加：会话重命名与提问分叉（0.15.2）— 已完成

- 会话重命名：`ui/menu.rs` 会话列表每行新增铅笔按钮，打开 `Overlay::AiSessionRename(id)` 单字段表单（`ui/dialog/group.rs::ai_session_rename_form`、`forms.rs` 预填原标题、`save/mod.rs` 分发）；`app/ai.rs::rename_ai_session` 去首尾空白、限制 60 字、保存失败回滚原标题，空名称 / 会话不存在返回错误留在表单内，成功走保存 toast 并关闭弹窗。
- 提问分叉：`ui/ai.rs` 用户消息操作行新增 `git-branch` 图标按钮，调用 `app/ai.rs::fork_ai_session_from`：复制会话开头到所选提问及其回答（截至下一条用户提问前，含工具记录），沿用原会话模式，标题追加「（分叉）」后缀（原标题为空取首条用户提问，总长限 60 字），新建并切换到新会话、滚到底部、弹成功 toast；请求进行中沿用 `ai.panel.busy_hint` 阻止。提取纯函数 `fork_message_end`、`fork_session_title`。
- 文案：中英同步新增 `ai.panel.fork_hint`、`ai.panel.fork_title_suffix`、`ai.panel.forked`、`dialog.ai.title_rename_session`、`dialog.shared.field_session_name`、`dialog.save.session_renamed`、`dialog.save.session_title_required`、`dialog.save.session_not_found`。
- 测试：新增 `fork_message_end_includes_question_and_its_answer`、`fork_session_title_appends_suffix_and_limits_length`；`cargo check --all-targets` 通过，`cargo test` 全过（单元 108 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：会话列表铅笔按钮与重命名弹窗（预填、空名报错、保存后列表即时更新）；用户消息下分叉按钮生成「原标题（分叉）」新会话且历史截止到所选提问的回答、原会话不变；请求进行中分叉被阻止；图标显示与点击不误触发其它操作。

### 追加：macOS 自动更新读取系统代理（0.15.2）— 已完成

- 问题：Windows 已自动读取系统代理（注册表 `ProxyEnable` + `ProxyServer`），macOS 上 `infra/net.rs::system_proxy()` 一直返回 `None`，从访达启动的 .app 也拿不到终端的 `HTTPS_PROXY` 等环境变量，检查更新 / 下载只能直连失败。
- 实现：`infra/net.rs` 按平台拆分 `system_proxy()`——macOS 调用 `scutil --proxy`（子进程输出全部捕获）并用纯函数 `parse_scutil_proxy` 解析顶层字典；层级按 `<dictionary>` / `<array>` / `}` 追踪，跳过 `ExceptionsList` 等嵌套项；优先级与 Windows 一致 HTTPS > HTTP > SOCKS，IPv6 主机自动加方括号，仅启用 PAC 时不误判；Linux 等其余平台保持 `None`。
- 文档：`net.rs`、`updater.rs` 顶部代理说明同步；`actions/mod.rs` 两个仅 Windows 使用的剪贴板校验函数补 `cfg_attr(not(target_os = "windows"), allow(dead_code))`，消除 macOS 上的 clippy 警告。
- 测试：新增 `scutil_proxy_outputs`（HTTPS 优先、回退 HTTP / SOCKS、全禁用、空输出、仅 PAC）；`cargo test` 全过（单元 109 项 + CLI 集成 5 / 6 / 4 / 12 项），`cargo clippy --all-targets` 零警告。
- 待手动复测：macOS 打包后的 .app 从访达启动，开启系统代理时「检查更新」与下载可正常联网；关闭系统代理后走直连。

### 后续（本轮不做）

- 按实际使用再补命令；资源 CRUD 若需要再评估是否走 `import` / `export`。
- **CLI 访问口令 + 短期令牌（想法，未排期）**：给 `csman-cli` 加一层可选授权——用户在 GUI / CLI 设置一个全局访问口令；AI / 脚本拿口令换一个 24 小时有效的令牌，之后请求带令牌访问敏感能力；过期返回明确错误码提示用口令重新换取；改口令即让全部旧令牌失效。当前只做单个全局口令（每个口令都是全局权限），未来可扩展「多口令 / 面向不同 AI 或应用、单独撤销」。
  - **定位与边界（重要）**：它解决的是「AI 默认不该顺手拿到全部明文，用户显式给口令才临时放行；任务结束后可换口令收回」，以及让 AI 在令牌过期时知道要回头向用户要口令。它**不是**抵御本机同用户恶意进程的强安全边界——同用户进程仍可直接读系统凭据库或调用 `secret get` 的底层实现；如果以后要真正防得住，需要改成「密码派生密钥加密保管库」的架构（口令即解密钥匙），代价大、需单独评估。现在的定位是授权展示与防误用，不是加密保管库。
  - **口令与令牌**：口令不落盘明文，只存加盐慢哈希（如 Argon2id）作校验；令牌为高熵随机值，本地只存哈希 + 过期时间（不存明文），过期自动清理；固定 24h 有效期，失败尝试限速 / 退避；改口令或重置时清空所有令牌。
  - **传递方式**：口令与令牌都不走命令行明文参数（防历史 / 进程列表泄露）——口令经 stdin（如 `auth token --password-stdin`）或环境变量，令牌经环境变量（如 `CSMAN_TOKEN`）或 stdin；默认不把令牌持久化到磁盘，由调用方（AI 的会话环境）自己保存。错误码区分「未配置口令 / 缺少令牌 / 令牌过期 / 口令错误」，过期信息里提示重新换取，方便 AI 自动回头向用户要口令。
  - **保护范围**：先覆盖直接或间接使用凭据的命令——`secret get`、`ssh`（自动用已存密码），以及未来的 `secret set` / `secret remove`、`export --with-password`；只读元数据与 `run` / `project` / `note` 默认不受阻。口令未设置时保持当前无门槛行为（可选开启，避免破坏已有自动化和集成测试）；GUI 内的操作视为用户本人已授权，不要求令牌（只在 CLI 入口校验，实现层仍保持唯一）。
  - **待定**：是否也把 `run` / 写入类命令纳入令牌保护；是否提供「记住令牌到系统凭据库 / 文件」的便利选项（会降低防护边界）；是否需要在 GUI 里提供口令设置、令牌列表与一键全部撤销页面。

## 功能候选（原 CHANGELOG 待开发项）

### 近期（性价比高）

- 备份项目功能：目前只有全局备份，要推出项目级别的备份——右键项目「备份此项目」，把该项目 YAML（含备忘录）导出到独立文件，恢复时选文件导入。与既有的分享设计衔接：导出 YAML 是给别人的（不带备忘录），备份是给自己的（带备忘录）
- 复制项目功能：对于已有的项目，可以创建副本，名字就是 原名字 + _copy，比如原来叫「test」，复制后就是「test_copy」。复制后项目的所有连接、数据库、脚本、变量等都要复制一份，只是名字不同（密码凭据一并迁移）；数据通道可与项目级备份复用
- 拖拽项目到分组：侧栏项目行直接拖到组头上松手即换组（现在改分组只能开项目表单点选），复用设置页分组排序的拖拽组件
- 键盘流：Ctrl+F 聚焦侧栏搜索、Ctrl+N 新建项目、Esc 逐层关闭弹窗 / 菜单 / 备忘录子页面，高频操作不全靠鼠标
- 搜索命中高亮：侧栏搜索时把命中关键词标亮，一眼看出项目为什么被搜出来
- YAML 损坏自救：配置文件写坏半截时不再启动报错——加载失败自动把坏文件改名留底，用空配置启动并在状态栏警告，数据不丢
- 模型层单测：为分组写层函数（归档 / 取消归档 / 重命名 / 解散 / 项目改名同步隐藏标记）补「改 → 存 → 重载 → 断言」单测，也是自动更新兼容性验证方案的地基

### 中期

- 为 csman 应用设计自动更新兼容性验证方案：维护最老支持版本与当前版本的配置快照，编写集成测试用新版代码加载各版本 YAML/凭据格式，断言字段完整、启动不崩溃；发布前手动走一遍从旧版本到新版的更新链路，含下载失败回滚验证，确保数据不丢、旧配置向后兼容。

## 待确认的决策

开工前只需先定第 1 条（影响步骤 3），第 2 / 3 / 4 条到步骤 4、5 之前再定即可。

1. **二进制形态**：**已确认**采用独立控制台程序 `csman-cli`（Windows 下输出与退出码可靠；打包与更新器同步带两个可执行文件）。
2. **写入边界**：`note` / `project` / `secret` / `backup` 这几组写入够不够？链接、隧道、数据库、连接、打开方式等资源的 CRUD 是否留到 `import` / `export` 或永久留给 GUI。
3. **`secret get` 是否允许明文输出**：**已确认允许**。`secret get` 是 CLI 唯一明文出口，普通文本模式 stdout 只输出值，`--json` 放统一信封。
4. **`run` / `ssh` 的执行方式**：**已确认当前进程直接执行**——继承 stdio、透传子进程退出码，不新开终端窗口；需要先看命令时用 `--print`。
