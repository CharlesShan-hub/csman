//! CLI 输出约定：统一 JSON 信封、文本输出、错误与退出码。

use std::io::Write;

use serde_json::{Value, json};

use crate::infra::i18n::{t, tf};

/// 退出码：0 成功；1 业务失败；2 用法错误；3 破坏性操作缺少 `--yes`。
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILURE: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_CONFIRM: i32 = 3;

/// 用法错误时提示如何查看完整用法（给人类与 AI 的同一句提示）。
pub fn usage_hint() -> &'static str {
    t("cli.output.usage_hint")
}

/// 一次成功命令的输出：同一份数据的 JSON 形态与人类可读文本。
pub struct Response {
    pub data: Value,
    pub text: String,
}

impl Response {
    pub fn new(data: Value, text: String) -> Self {
        Self { data, text }
    }
}

#[derive(Debug)]
pub struct CliError {
    pub code: &'static str,
    pub message: String,
    pub exit: i32,
}

impl CliError {
    /// 业务失败（不存在、读取失败等），退出码 1。
    pub fn failure(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            exit: EXIT_FAILURE,
        }
    }

    /// 用法错误（参数组合不合法等），退出码 2。
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            code: "usage",
            message: message.into(),
            exit: EXIT_USAGE,
        }
    }

    /// 破坏性操作缺少 `--yes` 确认，退出码 3。
    pub fn confirmation(message: impl Into<String>) -> Self {
        Self {
            code: "confirmation_required",
            message: message.into(),
            exit: EXIT_CONFIRM,
        }
    }
}

/// 成功输出：`--json` 走 `{"ok":true,"data":...}`，否则纯文本。
pub fn print_response(response: Response, json_mode: bool) -> Result<(), CliError> {
    if json_mode {
        let envelope = json!({ "ok": true, "data": response.data });
        let text = serde_json::to_string(&envelope).map_err(|err| {
            let error = err.to_string();
            CliError::failure(
                "serialize_error",
                tf("cli.output.serialize_failed", &[("error", &error)]),
            )
        })?;
        write_stdout(&text)
    } else {
        write_stdout(&response.text)
    }
}

/// 失败输出：`--json` 时 stdout 输出错误信封，stderr 始终给人类可读诊断。
pub fn report_error(error: &CliError, json_mode: bool) -> i32 {
    if json_mode {
        let message = if error.code == "usage" {
            format!("{}\n{}", error.message, usage_hint())
        } else {
            error.message.clone()
        };
        let envelope = json!({
            "ok": false,
            "error": { "code": error.code, "message": message }
        });
        if let Ok(text) = serde_json::to_string(&envelope) {
            let _ = write_stdout(&text);
        }
    }
    eprintln!("{}{}", t("cli.output.error_prefix"), error.message);
    if error.code == "usage" {
        eprintln!("{}", usage_hint());
    }
    error.exit
}

/// 直接向 stdout 写文本；不以换行结尾时补一个换行。
pub fn write_stdout(text: &str) -> Result<(), CliError> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|_| {
            if text.ends_with('\n') {
                Ok(())
            } else {
                stdout.write_all(b"\n")
            }
        })
        .and_then(|_| stdout.flush())
        .map_err(|err| {
            let error = err.to_string();
            CliError::failure(
                "io_error",
                tf("cli.output.write_stdout_failed", &[("error", &error)]),
            )
        })
}
