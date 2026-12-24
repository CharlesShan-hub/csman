//! `csman-cli`：面向 AI 与脚本的独立控制台程序。
//! 与 GUI 共用同一套实现层（数据目录、YAML、凭据），不初始化 GPUI。

fn main() {
    std::process::exit(csman::cli::run_from_env());
}
