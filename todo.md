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
