//! AI 工具调用：工具定义（JSON Schema）、执行与结果格式化。
//!
//! 三个工具，权限分级：
//! - `read_file` / `list_dir`：只读，自动执行；
//! - `run_command`：经系统 shell 真实执行命令，只读白名单命令（ls / cat / git status 等
//!   查看类）自动执行，其余或涉及 `.env` / 私钥 / 凭据 / token 等敏感文件的命令必须经
//!   GUI 确认弹窗放行后才会运行，工作目录固定为当前选中项目（AI 线程内执行，输出截断后
//!   回传模型）。
//!
//! 凭据红线：工具输出不做任何密钥解引用，`secret get` 类命令的产物会原样进入
//! 对话上下文——由系统提示词约束模型不要主动请求此类命令。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use genai::chat::Tool;
use serde_json::{Value, json};

use crate::infra::i18n::{t, tf};

/// 工具名（模型调用用，不翻译）。
pub const READ_FILE: &str = "read_file";
pub const LIST_DIR: &str = "list_dir";
pub const RUN_COMMAND: &str = "run_command";

/// 单个文件 / 目录条目的展示与回传上限（字符数）。
const MODEL_OUTPUT_CAP: usize = 64_000;
/// 聊天面板里展示的工具输出上限（字符数，模型侧上限更大）。
const DISPLAY_CAP: usize = 4_000;
/// 目录列举条目上限。
const LISTING_CAP: usize = 500;
/// 命令执行超时。
const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);
/// 二进制嗅探的采样长度。
const SNIFF_LEN: usize = 8192;
/// 与 GUI 同目录的 CLI 文件名。
#[cfg(windows)]
const CLI_BIN_NAME: &str = "csman-cli.exe";
#[cfg(not(windows))]
const CLI_BIN_NAME: &str = "csman-cli";

/// 一次工具执行的产物：`content` 回传模型，`display` 给聊天面板（已截断）。
pub struct ToolOutcome {
    pub content: String,
    pub display: String,
}

/// 组装工具定义（描述走当前语言文案）。
pub fn tool_defs() -> Vec<Tool> {
    vec![
        Tool::new(READ_FILE)
            .with_description(t("ai.tool.read_file_desc"))
            .with_schema(json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "File path; absolute, or relative to the project directory"
                    }
                },
                "required": ["path"]
            })),
        Tool::new(LIST_DIR)
            .with_description(t("ai.tool.list_dir_desc"))
            .with_schema(json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Directory path; absolute, or relative to the project directory"
                    }
                },
                "required": ["path"]
            })),
        Tool::new(RUN_COMMAND)
            .with_description(t("ai.tool.run_command_desc"))
            .with_schema(json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "Shell command line to execute"
                    }
                },
                "required": ["command"]
            })),
    ]
}

/// 是否需要用户确认才执行（run_command 是唯一会改状态的工具）。
pub fn needs_confirm(fn_name: &str) -> bool {
    fn_name == RUN_COMMAND
}

/// 从模型参数里取字符串字段（数字等其它类型也容忍成字符串）。
pub fn arg_str(args: &Value, key: &str) -> Option<String> {
    match args.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// 分发执行（不含 run_command——它在 AI 线程里经确认通道单独处理）。
pub fn execute(fn_name: &str, args: &Value, cwd: &str) -> Option<ToolOutcome> {
    match fn_name {
        READ_FILE => arg_str(args, "path").map(|path| read_file_outcome(&path, cwd)),
        LIST_DIR => arg_str(args, "path").map(|path| list_dir_outcome(&path, cwd)),
        _ => None,
    }
}

/// 用户拒绝执行命令时的回传与展示。
pub fn denied_outcome(command: &str) -> ToolOutcome {
    let display = format!("$ {command}\n{}", t("ai.tool.denied"));
    ToolOutcome {
        content: t("ai.tool.denied").to_string(),
        display,
    }
}

/// 模型调用了未注册工具时的兜底。
pub fn unknown_outcome(fn_name: &str) -> ToolOutcome {
    let message = tf("ai.tool.unknown", &[("name", fn_name)]);
    ToolOutcome {
        content: message.clone(),
        display: message,
    }
}

/// 读取文本文件（相对路径按项目目录解析；二进制拒绝；超限截断）。
pub fn read_file_outcome(path: &str, cwd: &str) -> ToolOutcome {
    let resolved = resolve_path(path, cwd);
    let header = format!("read_file {path}");
    match std::fs::read(&resolved) {
        Ok(bytes) => {
            if bytes.is_empty() {
                return plain_outcome(&header, t("ai.tool.empty_file"));
            }
            if is_binary(&bytes) {
                return plain_outcome(&header, t("ai.tool.binary_file"));
            }
            let text = String::from_utf8_lossy(&bytes);
            let (content, display) = clip_pair(&header, &text, MODEL_OUTPUT_CAP, DISPLAY_CAP);
            ToolOutcome { content, display }
        }
        Err(err) => io_outcome(&header, &err.to_string()),
    }
}

/// 列目录（目录在前、文件在后，按名字排序；附文件大小）。
pub fn list_dir_outcome(path: &str, cwd: &str) -> ToolOutcome {
    let resolved = resolve_path(path, cwd);
    let header = format!("list_dir {path}");
    match std::fs::read_dir(&resolved) {
        Ok(entries) => {
            let mut dirs: Vec<String> = Vec::new();
            let mut files: Vec<String> = Vec::new();
            let mut truncated = false;
            for entry in entries.take(LISTING_CAP + 1) {
                let Ok(entry) = entry else { continue };
                if dirs.len() + files.len() >= LISTING_CAP {
                    truncated = true;
                    break;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                match entry.file_type() {
                    Ok(ft) if ft.is_dir() => dirs.push(format!("{name}/")),
                    _ => {
                        let size = entry
                            .metadata()
                            .map(|m| format_bytes(m.len()))
                            .unwrap_or_default();
                        files.push(if size.is_empty() {
                            name
                        } else {
                            format!("{name}  ({size})")
                        });
                    }
                }
            }
            if dirs.is_empty() && files.is_empty() && !truncated {
                return plain_outcome(&header, t("ai.tool.empty_dir"));
            }
            dirs.sort();
            files.sort();
            let mut listing = String::new();
            for line in dirs.iter().chain(files.iter()) {
                listing.push_str(line);
                listing.push('\n');
            }
            if truncated {
                listing.push_str(&tf(
                    "ai.tool.listing_truncated",
                    &[("count", &LISTING_CAP.to_string())],
                ));
                listing.push('\n');
            }
            let (content, display) =
                clip_pair(&header, listing.trim_end(), MODEL_OUTPUT_CAP, DISPLAY_CAP);
            ToolOutcome { content, display }
        }
        Err(err) => io_outcome(&header, &err.to_string()),
    }
}

/// 经系统 shell 执行命令（仅在用户确认后调用）。返回 (成功与否, 输出文本)。
pub fn run_shell(command: &str, cwd: &str) -> (bool, String) {
    let dir = PathBuf::from(cwd);
    if !dir.is_dir() {
        return (false, tf("ai.tool.bad_cwd", &[("path", cwd)]).to_string());
    }
    let mut cmd = shell_command(command);
    let inherited_path = std::env::var_os("PATH");
    let exe = std::env::current_exe().ok();
    if let Some(path) = path_with_sibling_cli(
        exe.as_deref().and_then(Path::parent),
        inherited_path.as_deref(),
    ) {
        cmd.env("PATH", path);
    }
    cmd.current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => return (false, err.to_string()),
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child
                    .wait_with_output()
                    .map(|out| {
                        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        if !stderr.is_empty() {
                            if !text.is_empty() {
                                text.push('\n');
                            }
                            text.push_str(&stderr);
                        }
                        text
                    })
                    .unwrap_or_default();
                let ok = status.success();
                if !ok && let Some(code) = status.code() {
                    let note = tf("ai.tool.exit_code", &[("code", &code.to_string())]);
                    return (ok, finish_output(&output, MODEL_OUTPUT_CAP, &note));
                }
                return (ok, clip_plain(&output, MODEL_OUTPUT_CAP));
            }
            Ok(None) => {
                if started.elapsed() >= COMMAND_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return (
                        false,
                        tf(
                            "ai.tool.timeout",
                            &[("seconds", &COMMAND_TIMEOUT.as_secs().to_string())],
                        )
                        .to_string(),
                    );
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(err) => return (false, err.to_string()),
        }
    }
}

/// run_command 工具的确认后执行产物。
pub fn run_command_outcome(command: &str, cwd: &str) -> ToolOutcome {
    let (_, output) = run_shell(command, cwd);
    let header = format!("$ {command}");
    let (content, display) = clip_pair(&header, output.trim(), MODEL_OUTPUT_CAP, DISPLAY_CAP);
    ToolOutcome { content, display }
}

// ---------- run_command 只读白名单 ----------

/// 免确认的只读命令（unix 常用查询类 + windows cmd 只读内置）。
const READONLY_COMMANDS: &[&str] = &[
    "ls", "cat", "head", "tail", "grep", "rg", "find", "tree", "fd", "pwd", "which", "whereis",
    "file", "stat", "du", "df", "wc", "diff", "cmp", "cut", "uniq", "sort", "echo", "printf",
    "date", "cal", "env", "printenv", "whoami", "id", "groups", "hostname", "uname", "uptime",
    "ps", "lsof", "jq", // windows cmd 只读内置
    "dir", "type", "where", "tasklist", "ver", "vol", "findstr",
];

/// git 的只读子命令（branch / tag / config / remote 等有写形态，不放行）。
const GIT_READONLY_SUBCOMMANDS: &[&str] = &[
    "status",
    "log",
    "diff",
    "show",
    "rev-parse",
    "blame",
    "ls-files",
    "ls-remote",
    "describe",
    "shortlog",
    "reflog",
    "grep",
    "merge-base",
];

/// find 的写 / 执行类参数。
const FIND_DANGEROUS_ARGS: &[&str] = &[
    "-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprint0", "-fprint1", "-fprintB",
    "-fprintf",
];

/// fd 的执行类参数。
const FD_DANGEROUS_ARGS: &[&str] = &["-x", "--exec", "-X", "--exec-batch"];

/// 敏感目录：只读命令指向其中内容或目录本身都要回退确认。
const SENSITIVE_DIRS: &[&str] = &[".ssh", ".aws", ".gnupg", ".kube", ".docker", ".azure"];
/// 敏感文件名（小写精确匹配）。
const SENSITIVE_FILES: &[&str] = &[
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".git-credentials",
    ".htpasswd",
    ".pgpass",
    ".my.cnf",
    ".dockercfg",
    ".vault-token",
    ".terraformrc",
    ".credentials",
    ".credentials.json",
    ".secrets",
    ".token",
    "credentials.json",
    "secrets.yaml",
    "secrets.yml",
    "secrets.json",
    "auth.json",
    "token.txt",
    "token.json",
    "access_token",
    "access_token.txt",
    "access_token.json",
    "refresh_token",
    "refresh_token.txt",
    "refresh_token.json",
    "auth_token",
    "auth_token.txt",
    "auth_token.json",
];
/// 敏感扩展名（私钥 / 证书库 / token 文件，含通配符写法如 `"*.pem"`）。
const SENSITIVE_SUFFIXES: &[&str] = &[
    ".pem", ".key", ".p12", ".pfx", ".ppk", ".jks", ".keystore", ".kdbx", ".p8", ".token",
];
/// 常见 SSH 私钥文件名前缀（`id_rsa`、`id_rsa.pub`、`id_ed25519_old` 等）。
const SENSITIVE_KEY_PREFIXES: &[&str] = &["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"];
/// 不读取文件的只读命令：`echo .env` 之类的纯文本输出不做敏感路径检查。
const NON_FILE_COMMANDS: &[&str] = &[
    "echo", "printf", "date", "cal", "env", "printenv", "whoami", "id", "groups", "hostname",
    "uname", "uptime", "ps", "tasklist", "which", "where", "whereis", "pwd", "ver", "vol",
];

/// run_command 的免确认判定：整条命令（含管道、多段）全部落在只读白名单内才免确认。
/// 保守取向：重定向到普通文件、命令替换（$() / 反引号 / 进程替换）、sudo 前缀、
/// find / fd 的执行类参数、sort -o、git 与 csman-cli 的非只读子命令，一律回退弹窗确认。
pub fn is_readonly_shell_command(command: &str) -> bool {
    if command.trim().is_empty() {
        return false;
    }
    shell_segments(command)
        .iter()
        .all(|segment| segment_is_readonly(segment))
}

/// 引号感知切出 shell 顶层命令段：引号内的 | ; & 不分段；2>&1 的 & 是 fd 复制不是后台分隔。
fn shell_segments(command: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for ch in command.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => {
                current.push(ch);
                escaped = true;
            }
            '\'' if !in_double => {
                in_single = !in_single;
                current.push(ch);
            }
            '"' if !in_single => {
                in_double = !in_double;
                current.push(ch);
            }
            '|' | ';' | '&' if !in_single && !in_double => {
                // 紧跟在 > 后的 & 属于 fd 复制（2>&1），保留在段内
                if ch == '&' && current.ends_with('>') {
                    current.push(ch);
                } else {
                    segments.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    segments.push(current);
    segments
}

/// 单段命令是否只读。
fn segment_is_readonly(segment: &str) -> bool {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return true; // 操作符两侧多余空白
    }
    // 命令替换 / 进程替换可能夹带任意命令：一律回退确认
    if trimmed.contains("$(") || trimmed.contains('`') || trimmed.contains("<(") {
        return false;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.iter().any(|token| redirect_is_dangerous(token)) {
        return false;
    }
    let name = command_name(tokens[0]);
    if !NON_FILE_COMMANDS.contains(&name)
        && tokens[1..]
            .iter()
            .any(|token| token_touches_sensitive_path(token))
    {
        return false;
    }
    match name {
        "git" => git_readonly(&tokens[1..]),
        "csman-cli" => csman_cli_readonly(&tokens[1..]),
        "find" => !tokens[1..]
            .iter()
            .any(|token| FIND_DANGEROUS_ARGS.contains(token)),
        "fd" => !tokens[1..]
            .iter()
            .any(|token| FD_DANGEROUS_ARGS.contains(token)),
        // sort -o 落盘
        "sort" => !tokens[1..].contains(&"-o"),
        _ => READONLY_COMMANDS.contains(&name),
    }
}

/// 重定向是否危险：目标是 fd 复制（2>&1 / >&2）或 /dev/null 视为无害，
/// 写普通文件一律回退确认；无法识别目标的粘连写法（如 >f）按危险处理。
fn redirect_is_dangerous(token: &str) -> bool {
    let Some(pos) = token.find('>') else {
        return false;
    };
    let target = token[pos + 1..].trim_start_matches(['>', '&']);
    !matches!(target, "1" | "2" | "/dev/null")
}

/// 取命令主名：去路径（unix 与 windows 分隔符都处理）。
fn command_name(token: &str) -> &str {
    token.rsplit(['/', '\\']).next().unwrap_or(token)
}

/// 命令参数是否指向敏感文件 / 目录（`.env`、私钥、凭据、token 等）。
/// 保守识别：命中即放弃免确认，交由弹窗让用户决定；搜索关键词（如 `grep token`）不误伤。
fn token_touches_sensitive_path(token: &str) -> bool {
    let normalized = token.replace('\\', "/").to_ascii_lowercase();
    normalized.split(['/', ':', '=', ',']).any(|fragment| {
        let fragment = fragment.trim_matches(|ch: char| {
            !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | '*' | '?'))
        });
        is_sensitive_fragment(fragment)
    })
}

/// 单个路径片段是否为敏感文件名 / 目录名。
fn is_sensitive_fragment(fragment: &str) -> bool {
    if fragment.is_empty() {
        return false;
    }
    if SENSITIVE_DIRS.contains(&fragment) || SENSITIVE_FILES.contains(&fragment) {
        return true;
    }
    // .env / .env.local / .env.production / prod.env / foo.env.local
    if fragment.starts_with(".env") || fragment.ends_with(".env") || fragment.contains(".env.") {
        return true;
    }
    // `.*`、`.e*` 这类点文件通配可能扫到隐藏的敏感文件
    if fragment.starts_with('.') && (fragment.contains('*') || fragment.contains('?')) {
        return true;
    }
    if SENSITIVE_SUFFIXES
        .iter()
        .any(|suffix| fragment.ends_with(suffix))
    {
        return true;
    }
    if SENSITIVE_KEY_PREFIXES.iter().any(|prefix| {
        fragment
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    }) {
        return true;
    }
    // foo_token / foo_token.txt / foo_token.json；避免误伤 token.rs、tokenizer.md
    fragment.ends_with("_token")
        || fragment.ends_with("_token.txt")
        || fragment.ends_with("_token.json")
}

/// git 只读子命令判断；裸 `git` 进交互模式不放行，`stash list` 只读、其余 stash 子命令写状态。
fn git_readonly(args: &[&str]) -> bool {
    let Some(sub) = args.first() else {
        return false;
    };
    GIT_READONLY_SUBCOMMANDS.contains(sub) || (*sub == "stash" && args.get(1) == Some(&"list"))
}

/// csman-cli 只读子命令判断：版本 / 帮助 / skill / doctor 与各域的 list / show 类查询。
fn csman_cli_readonly(args: &[&str]) -> bool {
    let Some(sub) = args.first() else {
        return true; // 裸命令只打印用法
    };
    match *sub {
        "version" | "--version" | "-V" | "--help" | "-h" | "help" | "skill" | "doctor" => true,
        "project" => matches!(args.get(1).copied(), Some("list" | "show")),
        "note" => matches!(args.get(1).copied(), Some("list" | "show")),
        "language" => args.get(1) == Some(&"list"),
        "setting" | "group" | "resource" => args.get(1) == Some(&"list"),
        "backup" => args.get(1) == Some(&"info"),
        _ => false,
    }
}

// ---------- 内部工具函数 ----------

/// 相对路径按项目目录解析；空路径回落到项目目录本身。
fn resolve_path(path: &str, cwd: &str) -> PathBuf {
    let raw = Path::new(path.trim());
    if raw.is_absolute() || path.trim().is_empty() {
        if path.trim().is_empty() {
            PathBuf::from(cwd)
        } else {
            raw.to_path_buf()
        }
    } else {
        Path::new(cwd).join(raw)
    }
}

/// 嗅探是否二进制：采样段含 NUL 即视为二进制。
fn is_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(SNIFF_LEN)].contains(&0)
}

/// 纯消息产物（无输出体）。
fn plain_outcome(header: &str, message: &str) -> ToolOutcome {
    ToolOutcome {
        content: format!("{header}\n{message}"),
        display: format!("{header}\n{message}"),
    }
}

/// IO 失败产物（路径不存在等，附系统错误文本便于模型自纠）。
fn io_outcome(header: &str, err: &str) -> ToolOutcome {
    let message = tf("ai.tool.io_error", &[("message", err)]);
    ToolOutcome {
        content: format!("{header}\n{message}"),
        display: format!("{header}\n{message}"),
    }
}

/// 组装「头部 + 正文」，模型侧与展示侧分别按上限截断。
fn clip_pair(header: &str, body: &str, model_cap: usize, display_cap: usize) -> (String, String) {
    let content = clip_with_note(header, body, model_cap);
    let display = clip_with_note(header, body, display_cap);
    (content, display)
}

/// 拼接头部与正文并在超过 `cap` 字符时加截断说明（按字符而非字节，避免切坏多字节）。
fn clip_with_note(header: &str, body: &str, cap: usize) -> String {
    let budget = cap.saturating_sub(header.chars().count() + 2);
    let mut text = String::from(header);
    text.push('\n');
    let total = body.chars().count();
    let clipped: String = body.chars().take(budget).collect();
    text.push_str(&clipped);
    if total > budget {
        text.push('\n');
        text.push_str(&tf("ai.tool.truncated", &[("total", &total.to_string())]));
    }
    text
}

/// 无头部的纯文本截断。
fn clip_plain(text: &str, cap: usize) -> String {
    let total = text.chars().count();
    if total <= cap {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(cap).collect();
    clipped.push('\n');
    clipped.push_str(&tf("ai.tool.truncated", &[("total", &total.to_string())]));
    clipped
}

/// 无头部但需要附加说明的输出（命令退出码 / 超时等）。
fn finish_output(body: &str, cap: usize, note: &str) -> String {
    let mut text = clip_plain(
        body.trim_end(),
        cap.saturating_sub(note.chars().count() + 2),
    );
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(note);
    text
}

/// 文件大小的可读格式。
fn format_bytes(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// 若 GUI 同目录存在 `csman-cli`，把该目录放到 PATH 最前，避免命中 PATH 中的旧版 CLI。
fn path_with_sibling_cli(
    cli_dir: Option<&Path>,
    current: Option<&std::ffi::OsStr>,
) -> Option<std::ffi::OsString> {
    let dir = cli_dir?;
    if !dir.join(CLI_BIN_NAME).is_file() {
        return None;
    }
    let mut entries = vec![dir.to_path_buf()];
    if let Some(current) = current {
        entries.extend(std::env::split_paths(current));
    }
    std::env::join_paths(entries).ok()
}

/// 平台 shell：类 Unix 走 sh -c，Windows 走 cmd /C。
#[cfg(unix)]
fn shell_command(command: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command);
    cmd
}

#[cfg(windows)]
fn shell_command(command: &str) -> Command {
    let mut cmd = Command::new("cmd");
    cmd.arg("/C").arg(command);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn arg_str_reads_strings_and_numbers() {
        let args = json!({"path": "src/main.rs", "count": 3});
        assert_eq!(arg_str(&args, "path").as_deref(), Some("src/main.rs"));
        assert_eq!(arg_str(&args, "count").as_deref(), Some("3"));
        assert_eq!(arg_str(&args, "missing"), None);
    }

    #[test]
    fn needs_confirm_only_for_run_command() {
        assert!(needs_confirm(RUN_COMMAND));
        assert!(!needs_confirm(READ_FILE));
        assert!(!needs_confirm(LIST_DIR));
        assert!(!needs_confirm("nope"));
    }

    #[test]
    fn sibling_cli_dir_is_prepended_to_path() {
        let dir = std::env::temp_dir().join(format!("csman-ai-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CLI_BIN_NAME), b"").unwrap();
        let existing = std::env::join_paths([std::env::temp_dir()]).unwrap();
        let joined = path_with_sibling_cli(Some(&dir), Some(&existing)).expect("应注入同目录 CLI");
        assert_eq!(std::env::split_paths(&joined).next().unwrap(), dir);
        assert!(path_with_sibling_cli(None, Some(&existing)).is_none());
        let empty_dir = dir.join("empty");
        std::fs::create_dir_all(&empty_dir).unwrap();
        assert!(path_with_sibling_cli(Some(&empty_dir), Some(&existing)).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn readonly_shell_commands_run_without_confirmation() {
        let commands = [
            "ls",
            "ls -la notes/",
            "cat README.md",
            "head -n 20 src/main.rs",
            "tail -n 5 app.log",
            "grep -rn TODO src/",
            "grep \"foo|bar\" data.txt", // 引号内的操作符不分段
            "ls | head -n 3",
            "cat a.txt 2>&1 | head", // fd 复制不算后台分隔
            "ls 2>/dev/null",
            "ps aux | wc -l",
            "which cargo",
            "du -sh .",
            "df -h",
            "find . -name \"*.md\"",
            "tree -L 2",
            "git status",
            "git log --oneline -5",
            "git diff HEAD",
            "git rev-parse HEAD",
            "git stash list",
            "csman-cli --version",
            "csman-cli project list",
            "csman-cli note show pkm 标题",
            "csman-cli setting list",
            "csman-cli group list",
            "csman-cli resource list --project pkm",
            "dir /b",      // windows cmd 只读内置
            "/bin/ls -la", // 带路径取 basename
        ];
        for command in commands {
            assert!(is_readonly_shell_command(command), "应免确认：{command}");
        }
    }

    #[test]
    fn write_side_shell_commands_still_require_confirmation() {
        let commands = [
            "rm -rf build",
            "touch out.txt",
            "mkdir dist",
            "mv a.txt b.txt",
            "cp a.txt b.txt",
            "echo hi > out.txt",
            "ls > out.txt",
            "cat a.txt >> log.txt",
            "git commit -m x",
            "git push",
            "git checkout -b feat",
            "git stash pop",
            "csman-cli project add",
            "csman-cli secret get db",
            "csman-cli setting set language en-US",
            "csman-cli group remove demo --yes",
            "csman-cli resource add site docs --project demo --url https://example.com",
            "csman-cli backup create",
            "find . -delete",
            "find . -name \"*.tmp\" -exec rm {} \\;",
            "fd -x ls",
            "sort -o out.txt input.txt",
            "python x.py",
            "sh -c 'ls'",
            "sudo ls",
            "ls $(pwd)",   // 命令替换
            "echo `date`", // 反引号替换
            "cat <(ls)",   // 进程替换
            "ls; rm x",    // 多段里有一段不认识
            "ls && touch f",
            "cmd > /dev/null && rm -rf /",
            "",
        ];
        for command in commands {
            assert!(!is_readonly_shell_command(command), "应弹确认：{command}");
        }
    }

    #[test]
    fn sensitive_file_commands_require_confirmation() {
        let commands = [
            "cat .env",
            "cat .env.local",
            "cat .env.example",
            "cat prod.env",
            "cat foo.env.local",
            "head -n 20 ./config/.env.production",
            "type .env",
            "ls .env*",
            "cat .env*",
            "cat .*", // 通配可能扫到隐藏敏感文件
            "cat \"my project/.env\"",
            "grep -rn API_KEY .env",
            "git diff -- .env",
            "git show HEAD:.env",
            "cat ~/.ssh/id_rsa",
            "cat \"/home/me/.ssh/config\"",
            "ls .ssh",
            "cat id_rsa",
            "cat id_ed25519.pub",
            "cat .aws/credentials",
            "cat /home/me/.aws/credentials",
            "cat \".aws/config\"",
            "cat .kube/config",
            "cat .docker/config.json",
            "cat server.pem",
            "cat cert.key",
            "cat keystore.p12",
            "cat fullchain.pfx",
            "type %USERPROFILE%\\.ssh\\id_ed25519",
            "cat C:\\Users\\me\\.aws\\credentials",
            "find . -name \"*.pem\"",
            "cat .npmrc",
            "cat .netrc",
            "cat .git-credentials",
            "cat .vault-token",
            "cat credentials.json",
            "cat secrets.yaml",
            "cat token.txt",
            "cat access_token.json",
            "cat api_token",
            "cat .token",
        ];
        for command in commands {
            assert!(!is_readonly_shell_command(command), "应弹确认：{command}");
        }
    }

    #[test]
    fn ordinary_readonly_commands_not_blocked_by_sensitive_check() {
        let commands = [
            "cat README.md",
            "cat src/token.rs",
            "cat src/credentials.rs",
            "cat docs/environment.md",
            "grep -rn token src/",
            "grep -rn API_KEY src/",
            "echo .env",
            "printf .env",
            "git log --oneline -5",
            "find . -name \"*.md\"",
        ];
        for command in commands {
            assert!(is_readonly_shell_command(command), "应免确认：{command}");
        }
    }

    #[test]
    fn tool_defs_cover_three_tools() {
        let defs = tool_defs();
        assert_eq!(defs.len(), 3);
        let names: Vec<String> = defs.iter().map(|tool| String::from(&tool.name)).collect();
        assert!(names.iter().any(|name| name == READ_FILE));
        assert!(names.iter().any(|name| name == LIST_DIR));
        assert!(names.iter().any(|name| name == RUN_COMMAND));
    }

    #[test]
    fn resolve_path_joins_relative_to_cwd() {
        let resolved = resolve_path("src/main.rs", "/tmp/proj");
        assert_eq!(resolved, PathBuf::from("/tmp/proj/src/main.rs"));
        let resolved = resolve_path("/etc/hosts", "/tmp/proj");
        assert_eq!(resolved, PathBuf::from("/etc/hosts"));
        // 空路径 = 项目目录本身（list_dir 当前目录）
        let resolved = resolve_path("  ", "/tmp/proj");
        assert_eq!(resolved, PathBuf::from("/tmp/proj"));
    }

    #[test]
    fn is_binary_detects_nul_bytes() {
        assert!(!is_binary(b"plain text"));
        assert!(is_binary(&[0x50, 0x4B, 0x00, 0x03]));
    }

    #[test]
    fn clip_with_note_reports_total_count() {
        let body = "a".repeat(30);
        let text = clip_with_note("head", &body, 20);
        assert!(text.starts_with("head\n"));
        assert!(text.contains("30"));
    }

    #[test]
    fn clip_plain_keeps_short_text() {
        assert_eq!(clip_plain("hello", 10), "hello");
        let long = "x".repeat(50);
        let clipped = clip_plain(&long, 10);
        assert!(clipped.contains("50"));
    }

    #[test]
    fn format_bytes_scales_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn read_file_reports_missing_file() {
        let outcome = read_file_outcome("no-such-file-xyz.txt", "/tmp");
        // 失败时只有头部 + 一行错误说明（错误文本随语言变化，不断言具体内容）
        assert!(
            outcome
                .content
                .starts_with("read_file no-such-file-xyz.txt\n")
        );
        assert_eq!(outcome.content.lines().count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn run_shell_captures_output_and_exit_code() {
        let (ok, output) = run_shell("echo csman-tools-ok", "/tmp");
        assert!(ok);
        assert_eq!(output.trim(), "csman-tools-ok");
        let (ok, output) = run_shell("exit 7", "/tmp");
        assert!(!ok);
        assert!(output.contains("7"));
        let (ok, _) = run_shell("echo hi", "/no/such/dir-xyz");
        assert!(!ok);
    }

    #[cfg(unix)]
    #[test]
    fn read_file_reads_real_file_with_header() {
        let dir = std::env::temp_dir().join("csman-ai-tools-test");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample.txt");
        std::fs::write(&file, "line1\nline2\n").unwrap();
        let outcome = read_file_outcome("sample.txt", &dir.to_string_lossy());
        assert!(outcome.content.starts_with("read_file sample.txt"));
        assert!(outcome.content.contains("line2"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn list_dir_lists_entries_and_sizes() {
        let dir = std::env::temp_dir().join("csman-ai-tools-listing");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("b.txt"), "abc").unwrap();
        std::fs::create_dir_all(dir.join("a-dir")).unwrap();
        let outcome = list_dir_outcome("", &dir.to_string_lossy());
        // 目录在前
        let dir_idx = outcome.display.find("a-dir/").expect("dir listed");
        let file_idx = outcome.display.find("b.txt").expect("file listed");
        assert!(dir_idx < file_idx);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 复现用户实测场景：向 AI 问「pkm 项目帮我介绍一下」，模型连续调用
    /// list_dir / read_file / run_command（含执行不存在的命令）后的完整工具层行为。
    #[cfg(unix)]
    #[test]
    fn pkm_project_scenario_tools_run_clean() {
        let dir = std::env::temp_dir().join("csman-ai-pkm-scenario");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::write(
            dir.join("README.md"),
            "# pkm\n\n个人知识管理项目。\n\n- 收集 / 整理 / 回顾\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes/采集.md"), "中文内容行\n第二行\n").unwrap();
        let cwd = dir.to_string_lossy().to_string();

        // ① list_dir 项目根（空路径 = cwd 本身）；中文文件名在子目录里，单独读取验证
        let listing = list_dir_outcome("", &cwd);
        assert!(listing.display.contains("README.md"));
        assert!(listing.display.contains("notes/"));
        let notes = list_dir_outcome("notes", &cwd);
        assert!(notes.display.contains("采集.md"));

        // ② read_file 中文内容（中英文件名各验一个）
        let readme = read_file_outcome("README.md", &cwd);
        assert!(readme.content.contains("个人知识管理项目"));
        assert!(readme.display.starts_with("read_file README.md"));
        let note = read_file_outcome("notes/采集.md", &cwd);
        assert!(note.content.contains("中文内容行"));

        // ③ read_file 路径写错：两行（头部 + 错误说明），模型可据此自纠
        let missing = read_file_outcome("no-such.md", &cwd);
        assert_eq!(missing.content.lines().count(), 2);

        // ④ run_command 执行不存在的命令（用户遇到的「csman-cli 不存在」场景）：
        //    非零退出 + 带退出码说明，不 panic、输出非空
        let (ok, output) = run_shell("csman-cli --version", &cwd);
        assert!(!ok);
        assert!(!output.trim().is_empty());
        let failed = run_command_outcome("csman-cli --version", &cwd);
        assert!(failed.display.starts_with("$ csman-cli --version"));
        assert!(!failed.content.is_empty());

        // ⑤ 正常命令照常工作
        let (ok, output) = run_shell("ls | head -n 1", &cwd);
        assert!(ok);
        assert!(!output.trim().is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }
}
