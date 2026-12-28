//! `csman-cli` 参数定义（clap derive）。

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::infra::i18n::t;

#[derive(Parser)]
#[command(
    name = "csman-cli",
    version,
    about = t("cli.args.about"),
    long_about = t("cli.args.long_about")
)]
pub struct Cli {
    /// 以 JSON 输出到 stdout（统一信封 ok / data / error）
    #[arg(long, global = true, help = t("cli.args.json"))]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 显示版本
    #[command(about = t("cli.args.version"))]
    Version,
    /// 项目资料
    #[command(about = t("cli.args.project"))]
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// 项目备忘
    #[command(about = t("cli.args.note"))]
    Note {
        #[command(subcommand)]
        command: NoteCommand,
    },
    /// 项目体检（只查本地路径 / 编辑器，不发网络请求）
    #[command(about = t("cli.args.doctor"))]
    Doctor {
        /// 只检查指定项目（省略则检查全部）
        #[arg(help = t("cli.args.doctor_project"))]
        project: Option<String>,
    },
    /// 界面语言（误切到不熟悉的语言时，可用 CLI 切换恢复）
    #[command(about = t("cli.args.language"))]
    Language {
        #[command(subcommand)]
        command: LanguageCommand,
    },
    /// 查看或修改全局设置（语言 / 外观 / 主题 / 代理 / 默认编辑器 / 默认终端）
    #[command(about = t("cli.args.setting"))]
    Setting {
        #[command(subcommand)]
        command: SettingCommand,
    },
    /// 分组管理（列出 / 新建 / 重命名 / 解散）
    #[command(about = t("cli.args.group"))]
    Group {
        #[command(subcommand)]
        command: GroupCommand,
    },
    /// 项目资源管理（connection / database / site / tunnel / open / script）
    #[command(about = t("cli.args.resource"))]
    Resource {
        #[command(subcommand)]
        command: Box<ResourceCommand>,
    },
    /// 输出给 AI 助手使用的 Skill 文档（SKILL.md）
    #[command(about = t("cli.args.skill"))]
    Skill {
        /// 写入技能根目录（生成 <目录>/csman/SKILL.md）
        #[arg(
            long,
            value_name = t("cli.args.vn_dir"),
            help = t("cli.args.skill_dir")
        )]
        dir: Option<PathBuf>,
        /// 自动安装到当前用户已有的 AI 技能目录（Trae / Claude 等）
        #[arg(long, conflicts_with = "dir", help = t("cli.args.skill_install"))]
        install: bool,
    },
    /// 运行项目脚本（省略脚本名时使用默认脚本；继承 stdio 并透传退出码）
    #[command(about = t("cli.args.run"))]
    Run {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 脚本名（省略则使用项目的默认脚本）
        #[arg(help = t("cli.args.run_script"))]
        script: Option<String>,
        /// 临时覆盖脚本参数（可重复，不落盘）
        #[arg(
            long = "arg",
            value_name = t("cli.args.vn_name_value"),
            help = t("cli.args.run_arg")
        )]
        arg: Vec<String>,
        /// 只输出最终执行命令，不执行
        #[arg(long, help = t("cli.args.run_print"))]
        print: bool,
    },
    /// 免密 SSH 连接项目（继承 stdio 并透传退出码）
    #[command(about = t("cli.args.ssh"))]
    Ssh {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 项目关联的连接名（省略且仅有一个连接时自动选用）
        #[arg(help = t("cli.args.ssh_connection"))]
        connection: Option<String>,
        /// 只输出最终 ssh 命令，不执行（不包含密码）
        #[arg(long, help = t("cli.args.ssh_print"))]
        print: bool,
        /// 远程命令（写在 `--` 之后，原样透传给 ssh）
        #[arg(
            last = true,
            allow_hyphen_values = true,
            value_name = t("cli.args.vn_remote"),
            help = t("cli.args.ssh_remote")
        )]
        remote: Vec<String>,
    },
    /// 读取保存的密钥 / 密码（唯一明文出口）
    #[command(about = t("cli.args.secret"))]
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// 加密备份：创建 / 查看 / 恢复
    #[command(about = t("cli.args.backup"))]
    Backup {
        #[command(subcommand)]
        command: BackupCommand,
    },
    /// 导出一条资源为可分享 YAML（默认不含密码，--with-password 才含）
    #[command(about = t("cli.args.export"))]
    Export {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 类型：connection / database / site / tunnel / secret / open
        #[arg(help = t("cli.args.export_kind"))]
        kind: String,
        /// 资源名（密钥用键名）
        #[arg(help = t("cli.args.export_name"))]
        name: String,
        /// 包含密码 / 密钥值（默认不导出密码）
        #[arg(long, help = t("cli.args.export_with_password"))]
        with_password: bool,
    },
    /// 导入 YAML（省略 --yes 时只输出导入计划预览，不写盘）
    #[command(about = t("cli.args.import"))]
    Import {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// YAML 文件路径；传 - 表示从标准输入读取
        #[arg(
            long,
            value_name = t("cli.args.vn_path_or_dash"),
            help = t("cli.args.import_file")
        )]
        file: String,
        /// 确认写入（省略时只输出预览，不落盘）
        #[arg(long, help = t("cli.args.import_yes"))]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum LanguageCommand {
    /// 列出可用语言与当前语言
    #[command(about = t("cli.args.language_list"))]
    List,
    /// 切换并保存界面语言
    #[command(about = t("cli.args.language_set"))]
    Set {
        /// 语言代码（见 language list）
        #[arg(help = t("cli.args.language_set_code"))]
        code: String,
    },
}

#[derive(Subcommand)]
pub enum BackupCommand {
    /// 创建加密备份（密码走 stdin；省略 --output 时写到用户目录）
    #[command(about = t("cli.args.backup_create"))]
    Create {
        /// 备份输出路径（省略则为 ~/csman-backup-YYYYMMDD-HHMMSS.csmanbak）
        #[arg(
            long,
            value_name = t("cli.args.vn_path"),
            help = t("cli.args.backup_create_output")
        )]
        output: Option<String>,
        /// 密码提示（可选，显示在备份信息里）
        #[arg(long, help = t("cli.args.backup_create_hint"))]
        hint: Option<String>,
        /// 从标准输入读取备份密码（必填，至少 8 位）
        #[arg(long, help = t("cli.args.backup_create_password_stdin"))]
        password_stdin: bool,
    },
    /// 查看备份头信息（不需要密码）
    #[command(about = t("cli.args.backup_info"))]
    Info {
        /// 备份文件路径
        #[arg(help = t("cli.args.backup_file_path"))]
        file: String,
    },
    /// 恢复备份并覆盖当前配置（需 --yes 确认；覆盖前自动留底）
    #[command(about = t("cli.args.backup_restore"))]
    Restore {
        /// 备份文件路径
        #[arg(help = t("cli.args.backup_file_path"))]
        file: String,
        /// 从标准输入读取备份密码（必填）
        #[arg(long, help = t("cli.args.backup_restore_password_stdin"))]
        password_stdin: bool,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum SecretCommand {
    /// 读取一个密钥值（stdout 只输出值；--json 放入统一信封）
    #[command(about = t("cli.args.secret_get"))]
    Get {
        /// 项目名（与 <键> 一起使用）
        #[arg(help = t("cli.args.secret_get_project"))]
        project: Option<String>,
        /// 密钥键（数据库密码用 db:<备忘名>）
        #[arg(help = t("cli.args.secret_key"))]
        key: Option<String>,
        /// 连接名：读取该全局连接的密码
        #[arg(
            long,
            conflicts_with_all = ["project", "key"],
            help = t("cli.args.secret_get_connection")
        )]
        connection: Option<String>,
    },
    /// 保存密钥 / 数据库密码 / 连接密码（值只从标准输入读取，不接受命令行明文）
    #[command(about = t("cli.args.secret_set"))]
    Set {
        /// 项目名（与 <键> 一起使用）
        #[arg(help = t("cli.args.secret_get_project"))]
        project: Option<String>,
        /// 密钥键（数据库密码用 db:<备忘名>）
        #[arg(help = t("cli.args.secret_key"))]
        key: Option<String>,
        /// 连接名：保存该全局连接的密码
        #[arg(
            long,
            conflicts_with_all = ["project", "key"],
            help = t("cli.args.secret_set_connection")
        )]
        connection: Option<String>,
        /// 从标准输入读取密钥值（去掉结尾换行；必填）
        #[arg(long, help = t("cli.args.secret_set_value_stdin"))]
        value_stdin: bool,
        /// 密钥描述（仅普通密钥；省略且已有条目时保留原描述）
        #[arg(long, help = t("cli.args.secret_set_description"))]
        description: Option<String>,
        /// 只输出将发生的变更，不写入（不读取标准输入）
        #[arg(long, help = t("cli.args.dry_run_no_stdin"))]
        dry_run: bool,
    },
    /// 删除密钥 / 数据库密码 / 连接密码（需 --yes 确认）
    #[command(about = t("cli.args.secret_remove"))]
    Remove {
        /// 项目名（与 <键> 一起使用）
        #[arg(help = t("cli.args.secret_get_project"))]
        project: Option<String>,
        /// 密钥键（数据库密码用 db:<备忘名>）
        #[arg(help = t("cli.args.secret_key"))]
        key: Option<String>,
        /// 连接名：删除该全局连接的密码
        #[arg(
            long,
            conflicts_with_all = ["project", "key"],
            help = t("cli.args.secret_remove_connection")
        )]
        connection: Option<String>,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long, help = t("cli.args.dry_run_no_yes"))]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum SettingCommand {
    /// 列出当前设置与可选项（语言 / 主题 / 编辑器 / 终端）
    #[command(about = t("cli.args.setting_list"))]
    List,
    /// 修改一项设置（key: language / appearance / theme / proxy / editor / terminal）
    #[command(about = t("cli.args.setting_set"))]
    Set {
        /// 设置项：language / appearance / theme / proxy / editor / terminal
        #[arg(help = t("cli.args.setting_set_key"))]
        key: String,
        /// 新值（default 或空字符串表示恢复默认 / 清除）
        #[arg(help = t("cli.args.setting_set_value"))]
        value: String,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum GroupCommand {
    /// 列出分组及项目数
    #[command(about = t("cli.args.group_list"))]
    List,
    /// 新建分组
    #[command(about = t("cli.args.group_add"))]
    Add {
        /// 分组名
        #[arg(help = t("cli.args.group_name"))]
        name: String,
    },
    /// 重命名分组（同步项目与侧栏状态）
    #[command(about = t("cli.args.group_rename"))]
    Rename {
        /// 原分组名
        #[arg(help = t("cli.args.group_name"))]
        name: String,
        /// 新分组名
        #[arg(help = t("cli.args.group_new_name"))]
        new_name: String,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
    /// 解散分组（组内项目回到未分组；需 --yes 确认）
    #[command(about = t("cli.args.group_remove"))]
    Remove {
        /// 分组名
        #[arg(help = t("cli.args.group_name"))]
        name: String,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long, help = t("cli.args.dry_run_no_yes"))]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum ResourceCommand {
    /// 列出资源（连接 / 数据库 / 站点 / 隧道 / 打开目标 / 脚本）
    #[command(about = t("cli.args.resource_list"))]
    List {
        /// 项目名（connection 可省略；其他类型必填）
        #[arg(long, help = t("cli.args.resource_project"))]
        project: Option<String>,
        /// 只看某类：connection / database / site / tunnel / open / script
        #[arg(long, help = t("cli.args.resource_kind"))]
        kind: Option<String>,
    },
    /// 新增资源
    #[command(about = t("cli.args.resource_add"))]
    Add {
        /// 类型：connection / database / site / tunnel / open / script
        #[arg(help = t("cli.args.resource_kind_arg"))]
        kind: String,
        /// 资源名
        #[arg(help = t("cli.args.resource_name"))]
        name: String,
        /// 所属项目（除 connection 外必填；connection 提供时同时关联到该项目）
        #[arg(long, help = t("cli.args.resource_project"))]
        project: Option<String>,
        #[command(flatten)]
        fields: ResourceFields,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
    /// 修改资源（只更新显式给出的字段）
    #[command(about = t("cli.args.resource_edit"))]
    Edit {
        /// 类型：connection / database / site / tunnel / open / script
        #[arg(help = t("cli.args.resource_kind_arg"))]
        kind: String,
        /// 资源名
        #[arg(help = t("cli.args.resource_name"))]
        name: String,
        /// 所属项目（除 connection 外必填）
        #[arg(long, help = t("cli.args.resource_project"))]
        project: Option<String>,
        /// 新名称（改名）
        #[arg(long, help = t("cli.args.resource_new_name"))]
        new_name: Option<String>,
        #[command(flatten)]
        fields: ResourceFields,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
    /// 删除资源（需 --yes 确认；删除 database / connection 会同时清理保存的密码）
    #[command(about = t("cli.args.resource_remove"))]
    Remove {
        /// 类型：connection / database / site / tunnel / open / script
        #[arg(help = t("cli.args.resource_kind_arg"))]
        kind: String,
        /// 资源名
        #[arg(help = t("cli.args.resource_name"))]
        name: String,
        /// 所属项目（除 connection 外必填）
        #[arg(long, help = t("cli.args.resource_project"))]
        project: Option<String>,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long, help = t("cli.args.dry_run_no_yes"))]
        dry_run: bool,
    },
}

#[derive(clap::Args)]
pub struct ResourceFields {
    /// 主机地址（connection / database）
    #[arg(long, help = t("cli.args.resource_host"))]
    pub host: Option<String>,
    /// 端口（connection / database）
    #[arg(long, help = t("cli.args.resource_port"))]
    pub port: Option<String>,
    /// 用户名（connection / database）
    #[arg(long, help = t("cli.args.resource_user"))]
    pub user: Option<String>,
    /// 网址（site）或连接 URL（connection）
    #[arg(long, help = t("cli.args.resource_url"))]
    pub url: Option<String>,
    /// 描述（site / script）
    #[arg(long, help = t("cli.args.resource_description"))]
    pub description: Option<String>,
    /// 数据库类型（database，如 mysql / postgres）
    #[arg(long = "db-kind", help = t("cli.args.resource_db_kind"))]
    pub db_kind: Option<String>,
    /// 数据库名（database）
    #[arg(long, help = t("cli.args.resource_database"))]
    pub database: Option<String>,
    /// 备注（database）
    #[arg(long, help = t("cli.args.resource_note"))]
    pub note: Option<String>,
    /// 隧道配置（tunnel）
    #[arg(long, help = t("cli.args.resource_config"))]
    pub config: Option<String>,
    /// 编辑器名（open；空字符串清除）
    #[arg(long, help = t("cli.args.resource_editor"))]
    pub editor: Option<String>,
    /// 目录（open）
    #[arg(long, help = t("cli.args.resource_dir"))]
    pub dir: Option<String>,
    /// 脚本命令（script）
    #[arg(long, help = t("cli.args.resource_cmd"))]
    pub cmd: Option<String>,
}

#[derive(Subcommand)]
pub enum ProjectCommand {
    /// 列出全部项目（含归档与隐藏，带状态标记）
    #[command(about = t("cli.args.project_list"))]
    List {
        /// 只列出指定分组
        #[arg(long, help = t("cli.args.project_list_group"))]
        group: Option<String>,
        /// 按关键词过滤（名称 / 路径 / 分组 / 描述）
        #[arg(long, help = t("cli.args.project_list_search"))]
        search: Option<String>,
    },
    /// 查看单个项目完整资料（不含任何密码 / 密钥值）
    #[command(about = t("cli.args.project_show"))]
    Show {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
    },
    /// 新增项目（分组不存在时自动登记到 config.groups）
    #[command(about = t("cli.args.project_add"))]
    Add {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        name: String,
        /// 项目目录（必须已存在）
        #[arg(help = t("cli.args.project_add_path"))]
        path: String,
        /// 分组（可选）
        #[arg(long, help = t("cli.args.project_add_group"))]
        group: Option<String>,
        /// 描述（可选）
        #[arg(long, help = t("cli.args.project_add_description"))]
        description: Option<String>,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
    /// 修改项目资料（至少指定一个修改项；改名同时迁移凭据与隐藏标记）
    #[command(about = t("cli.args.project_edit"))]
    Edit {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 新项目名
        #[arg(long, help = t("cli.args.project_edit_name"))]
        name: Option<String>,
        /// 新项目目录（必须已存在）
        #[arg(long, help = t("cli.args.project_edit_path"))]
        path: Option<String>,
        /// 分组（空字符串表示清除）
        #[arg(long, help = t("cli.args.project_edit_group"))]
        group: Option<String>,
        /// 描述（空字符串表示清除）
        #[arg(long, help = t("cli.args.project_edit_description"))]
        description: Option<String>,
        /// 默认脚本名（空字符串表示清除；脚本必须存在于项目）
        #[arg(long = "default-script", help = t("cli.args.project_edit_default_script"))]
        default_script: Option<String>,
        /// 只输出将发生的变更，不写入
        #[arg(long, help = t("cli.args.dry_run"))]
        dry_run: bool,
    },
    /// 从 projects.yaml 移出项目（不删目录与凭据；需 --yes 确认）
    #[command(about = t("cli.args.project_remove"))]
    Remove {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long, help = t("cli.args.dry_run_no_yes"))]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum NoteCommand {
    /// 列出项目备忘的标题与摘要
    #[command(about = t("cli.args.note_list"))]
    List {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
    },
    /// 查看单条备忘正文
    #[command(about = t("cli.args.note_show"))]
    Show {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 备忘标题
        #[arg(help = t("cli.args.note_title"))]
        title: String,
    },
    /// 新建或覆盖项目备忘（正文走文件或 stdin，避免 shell 引号与长文本）
    #[command(about = t("cli.args.note_set"))]
    Set {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 备忘标题
        #[arg(help = t("cli.args.note_title"))]
        title: String,
        /// 正文文件路径；传 - 表示从标准输入读取
        #[arg(
            long,
            value_name = t("cli.args.vn_path_or_dash"),
            help = t("cli.args.note_set_file")
        )]
        file: String,
        /// 只输出将发生的变更，不写入（不读取正文）
        #[arg(long, help = t("cli.args.dry_run_no_body"))]
        dry_run: bool,
    },
    /// 删除项目备忘（需 --yes 确认）
    #[command(about = t("cli.args.note_remove"))]
    Remove {
        /// 项目名
        #[arg(help = t("cli.args.project_name"))]
        project: String,
        /// 备忘标题
        #[arg(help = t("cli.args.note_title"))]
        title: String,
        /// 确认执行破坏性操作
        #[arg(long, help = t("cli.args.confirm_destructive"))]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long, help = t("cli.args.dry_run_no_yes"))]
        dry_run: bool,
    },
}
