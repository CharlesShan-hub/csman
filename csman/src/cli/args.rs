//! `csman-cli` 参数定义（clap derive）。

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "csman-cli",
    version,
    about = "csman 命令行：面向 AI 与脚本的无交互核心入口",
    long_about = "csman 命令行：面向 AI 与脚本的无交互核心入口\n\
        与图形界面 csman 共用同一份数据目录（CSMAN_HOME → 安装数据目录 → ~/.csman）与系统凭据库，改完互相可见。\n\
        不确定用法或输入有误时，运行 csman-cli skill 查看面向 AI 的完整用法。"
)]
pub struct Cli {
    /// 以 JSON 输出到 stdout（统一信封 ok / data / error）
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 显示版本
    Version,
    /// 项目资料
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// 项目备忘
    Note {
        #[command(subcommand)]
        command: NoteCommand,
    },
    /// 项目体检（只查本地路径 / 编辑器，不发网络请求）
    Doctor {
        /// 只检查指定项目（省略则检查全部）
        project: Option<String>,
    },
    /// 输出给 AI 助手使用的 Skill 文档（SKILL.md）
    Skill {
        /// 写入技能根目录（生成 <目录>/csman/SKILL.md）
        #[arg(long, value_name = "目录")]
        dir: Option<PathBuf>,
        /// 自动安装到当前用户已有的 AI 技能目录（Trae / Claude 等）
        #[arg(long, conflicts_with = "dir")]
        install: bool,
    },
    /// 运行项目脚本（省略脚本名时使用默认脚本；继承 stdio 并透传退出码）
    Run {
        /// 项目名
        project: String,
        /// 脚本名（省略则使用项目的默认脚本）
        script: Option<String>,
        /// 临时覆盖脚本参数（可重复，不落盘）
        #[arg(long = "arg", value_name = "名=值")]
        arg: Vec<String>,
        /// 只输出最终执行命令，不执行
        #[arg(long)]
        print: bool,
    },
    /// 免密 SSH 连接项目（继承 stdio 并透传退出码）
    Ssh {
        /// 项目名
        project: String,
        /// 项目关联的连接名（省略且仅有一个连接时自动选用）
        connection: Option<String>,
        /// 只输出最终 ssh 命令，不执行（不包含密码）
        #[arg(long)]
        print: bool,
        /// 远程命令（写在 `--` 之后，原样透传给 ssh）
        #[arg(last = true, allow_hyphen_values = true, value_name = "远程命令")]
        remote: Vec<String>,
    },
    /// 读取保存的密钥 / 密码（唯一明文出口）
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// 加密备份：创建 / 查看 / 恢复
    Backup {
        #[command(subcommand)]
        command: BackupCommand,
    },
    /// 导出一条资源为可分享 YAML（默认不含密码，--with-password 才含）
    Export {
        /// 项目名
        project: String,
        /// 类型：connection / database / site / tunnel / secret / open
        kind: String,
        /// 资源名（密钥用键名）
        name: String,
        /// 包含密码 / 密钥值（默认不导出密码）
        #[arg(long)]
        with_password: bool,
    },
    /// 导入 YAML（省略 --yes 时只输出导入计划预览，不写盘）
    Import {
        /// 项目名
        project: String,
        /// YAML 文件路径；传 - 表示从标准输入读取
        #[arg(long, value_name = "路径|-")]
        file: String,
        /// 确认写入（省略时只输出预览，不落盘）
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum BackupCommand {
    /// 创建加密备份（密码走 stdin；省略 --output 时写到用户目录）
    Create {
        /// 备份输出路径（省略则为 ~/csman-backup-YYYYMMDD-HHMMSS.csmanbak）
        #[arg(long, value_name = "路径")]
        output: Option<String>,
        /// 密码提示（可选，显示在备份信息里）
        #[arg(long)]
        hint: Option<String>,
        /// 从标准输入读取备份密码（必填，至少 8 位）
        #[arg(long)]
        password_stdin: bool,
    },
    /// 查看备份头信息（不需要密码）
    Info {
        /// 备份文件路径
        file: String,
    },
    /// 恢复备份并覆盖当前配置（需 --yes 确认；覆盖前自动留底）
    Restore {
        /// 备份文件路径
        file: String,
        /// 从标准输入读取备份密码（必填）
        #[arg(long)]
        password_stdin: bool,
        /// 确认执行破坏性操作
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum SecretCommand {
    /// 读取一个密钥值（stdout 只输出值；--json 放入统一信封）
    Get {
        /// 项目名（与 <键> 一起使用）
        project: Option<String>,
        /// 密钥键（数据库密码用 db:<备忘名>）
        key: Option<String>,
        /// 连接名：读取该全局连接的密码
        #[arg(long, conflicts_with_all = ["project", "key"])]
        connection: Option<String>,
    },
    /// 保存密钥 / 数据库密码（值只从标准输入读取，不接受命令行明文）
    Set {
        /// 项目名
        project: String,
        /// 密钥键（数据库密码用 db:<备忘名>）
        key: String,
        /// 从标准输入读取密钥值（去掉结尾换行；必填）
        #[arg(long)]
        value_stdin: bool,
        /// 密钥描述（仅普通密钥；省略且已有条目时保留原描述）
        #[arg(long)]
        description: Option<String>,
        /// 只输出将发生的变更，不写入（不读取标准输入）
        #[arg(long)]
        dry_run: bool,
    },
    /// 删除密钥 / 数据库密码（需 --yes 确认）
    Remove {
        /// 项目名
        project: String,
        /// 密钥键（数据库密码用 db:<备忘名>）
        key: String,
        /// 确认执行破坏性操作
        #[arg(long)]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum ProjectCommand {
    /// 列出全部项目（含归档与隐藏，带状态标记）
    List {
        /// 只列出指定分组
        #[arg(long)]
        group: Option<String>,
        /// 按关键词过滤（名称 / 路径 / 分组 / 描述）
        #[arg(long)]
        search: Option<String>,
    },
    /// 查看单个项目完整资料（不含任何密码 / 密钥值）
    Show {
        /// 项目名
        project: String,
    },
    /// 新增项目（分组不存在时自动登记到 config.groups）
    Add {
        /// 项目名
        name: String,
        /// 项目目录（必须已存在）
        path: String,
        /// 分组（可选）
        #[arg(long)]
        group: Option<String>,
        /// 描述（可选）
        #[arg(long)]
        description: Option<String>,
        /// 只输出将发生的变更，不写入
        #[arg(long)]
        dry_run: bool,
    },
    /// 修改项目资料（至少指定一个修改项；改名同时迁移凭据与隐藏标记）
    Edit {
        /// 项目名
        project: String,
        /// 新项目名
        #[arg(long)]
        name: Option<String>,
        /// 新项目目录（必须已存在）
        #[arg(long)]
        path: Option<String>,
        /// 分组（空字符串表示清除）
        #[arg(long)]
        group: Option<String>,
        /// 描述（空字符串表示清除）
        #[arg(long)]
        description: Option<String>,
        /// 默认脚本名（空字符串表示清除；脚本必须存在于项目）
        #[arg(long = "default-script")]
        default_script: Option<String>,
        /// 只输出将发生的变更，不写入
        #[arg(long)]
        dry_run: bool,
    },
    /// 从 projects.yaml 移出项目（不删目录与凭据；需 --yes 确认）
    Remove {
        /// 项目名
        project: String,
        /// 确认执行破坏性操作
        #[arg(long)]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum NoteCommand {
    /// 列出项目备忘的标题与摘要
    List {
        /// 项目名
        project: String,
    },
    /// 查看单条备忘正文
    Show {
        /// 项目名
        project: String,
        /// 备忘标题
        title: String,
    },
    /// 新建或覆盖项目备忘（正文走文件或 stdin，避免 shell 引号与长文本）
    Set {
        /// 项目名
        project: String,
        /// 备忘标题
        title: String,
        /// 正文文件路径；传 - 表示从标准输入读取
        #[arg(long, value_name = "路径|-")]
        file: String,
        /// 只输出将发生的变更，不写入（不读取正文）
        #[arg(long)]
        dry_run: bool,
    },
    /// 删除项目备忘（需 --yes 确认）
    Remove {
        /// 项目名
        project: String,
        /// 备忘标题
        title: String,
        /// 确认执行破坏性操作
        #[arg(long)]
        yes: bool,
        /// 只输出将发生的变更，不写入（无需 --yes）
        #[arg(long)]
        dry_run: bool,
    },
}
