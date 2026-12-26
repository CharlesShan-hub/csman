//! `csman-cli` 执行类命令集成测试：`run` / `ssh` / `secret get`。
//! 使用临时 `CSMAN_HOME` 与唯一连接名，不碰真实配置与凭据。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct TempHome {
    root: PathBuf,
    prod: String,
    staging: String,
}

impl TempHome {
    fn with_fixture(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("csman-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let demo = root.join("repo-demo");
        std::fs::create_dir_all(&demo).unwrap();
        std::fs::write(
            demo.join("justfile"),
            "output := \"default-out\"\nexport env := 'dev'\n\nbuild:\n    echo {{output}}\n\nparams target env=\"dev\":\n    echo {{target}} {{env}}\n",
        )
        .unwrap();
        let solo = root.join("repo-solo");
        std::fs::create_dir_all(&solo).unwrap();
        let demo_path = serde_json::to_string(&demo.display().to_string()).unwrap();
        let solo_path = serde_json::to_string(&solo.display().to_string()).unwrap();

        let pid = std::process::id();
        let prod = format!("cli_exec_prod_{pid}");
        let staging = format!("cli_exec_staging_{pid}");

        let projects = format!(
            "projects:
  - name: demo
    path: {demo_path}
    default_script: build
    script_args:
      build:
        env: prod
      params:
        env: saved-env
    just_values:
      output: custom
    connections:
      - {prod}
      - {staging}
    scripts:
      echo: echo hello-cli-run
      fail: exit 7
  - name: solo
    path: {solo_path}
    connections:
      - {prod}
    scripts:
      ls: echo solo
  - name: plain
    path: {demo_path}
"
        );
        std::fs::write(root.join("projects.yaml"), projects).unwrap();

        let connections = format!(
            "connections:
  {prod}:
    host: example.com
    port: 2222
    user: deploy
  {staging}:
    host: stage.example.com
    user: ops
"
        );
        std::fs::write(root.join("connections.yaml"), connections).unwrap();

        Self {
            root,
            prod,
            staging,
        }
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_csman-cli"))
        .args(args)
        .env("CSMAN_HOME", home)
        .output()
        .unwrap()
}

fn stdout_json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&text).unwrap_or_else(|err| panic!("stdout 不是合法 JSON：{err}\n{text}"))
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn run_print_resolves_default_script_and_args() {
    let home = TempHome::with_fixture("run-print");

    let default = run(&home.root, &["run", "demo", "--print", "--json"]);
    assert!(default.status.success(), "{}", stderr_text(&default));
    let value = stdout_json(&default);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["project"], "demo");
    assert_eq!(value["data"]["script"], "build");
    assert_eq!(value["data"]["executed"], false);
    assert_eq!(value["data"]["command"], "just --set output custom build");
    assert!(
        value["data"]["cwd"]
            .as_str()
            .unwrap()
            .ends_with("repo-demo")
    );

    let text = run(&home.root, &["run", "demo", "ECHO", "--print"]);
    assert!(text.status.success());
    assert_eq!(stdout_text(&text), "echo hello-cli-run\n");

    let saved = run(
        &home.root,
        &[
            "run",
            "demo",
            "params",
            "--arg",
            "target=prod",
            "--print",
            "--json",
        ],
    );
    assert!(saved.status.success(), "{}", stderr_text(&saved));
    let value = stdout_json(&saved);
    assert_eq!(
        value["data"]["command"],
        "just --set output custom params prod saved-env"
    );

    let overridden = run(
        &home.root,
        &[
            "run",
            "demo",
            "params",
            "--arg",
            "target=prod",
            "--arg",
            "env=staging",
            "--print",
            "--json",
        ],
    );
    assert!(overridden.status.success());
    let value = stdout_json(&overridden);
    assert_eq!(
        value["data"]["command"],
        "just --set output custom params prod staging"
    );
}

#[test]
fn run_executes_and_propagates_exit_code() {
    let home = TempHome::with_fixture("run-exec");

    let ok = run(&home.root, &["run", "demo", "echo"]);
    assert!(ok.status.success(), "{}", stderr_text(&ok));
    assert!(stdout_text(&ok).contains("hello-cli-run"));

    let failed = run(&home.root, &["run", "demo", "fail"]);
    assert_eq!(failed.status.code(), Some(7));
    assert_eq!(stdout_text(&failed), "");

    let json = run(&home.root, &["run", "demo", "echo", "--json"]);
    assert_eq!(json.status.code(), Some(2));
    let value = stdout_json(&json);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "usage");
    assert!(!stdout_text(&json).contains("hello-cli-run"));
    assert!(!stderr_text(&json).is_empty());
}

#[test]
fn run_errors_for_missing_script_and_args() {
    let home = TempHome::with_fixture("run-errors");

    let missing = run(&home.root, &["run", "demo", "missing", "--json"]);
    assert_eq!(missing.status.code(), Some(1));
    let value = stdout_json(&missing);
    assert_eq!(value["error"]["code"], "not_found");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains("没有脚本：missing"));
    assert!(message.contains("可用脚本："));
    assert!(message.contains("echo"));

    let no_default = run(&home.root, &["run", "solo", "--json"]);
    assert_eq!(no_default.status.code(), Some(1));
    let value = stdout_json(&no_default);
    assert_eq!(value["error"]["code"], "default_script_missing");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("可用脚本：ls")
    );

    let required = run(&home.root, &["run", "demo", "params", "--print", "--json"]);
    assert_eq!(required.status.code(), Some(1));
    let value = stdout_json(&required);
    assert_eq!(value["error"]["code"], "script_error");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains("参数 target 必填"));
    assert!(message.contains("参数签名：<target> [env=dev]"));

    let unknown = run(
        &home.root,
        &[
            "run", "demo", "echo", "--arg", "nope=1", "--print", "--json",
        ],
    );
    assert_eq!(unknown.status.code(), Some(1));
    let value = stdout_json(&unknown);
    assert_eq!(value["error"]["code"], "script_error");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("没有参数「nope」")
    );

    let malformed = run(
        &home.root,
        &["run", "demo", "echo", "--arg", "bad", "--print", "--json"],
    );
    assert_eq!(malformed.status.code(), Some(2));
    let value = stdout_json(&malformed);
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("名=值")
    );
}

#[test]
fn ssh_print_selects_connection_and_remote() {
    let home = TempHome::with_fixture("ssh-print");

    let chosen = run(
        &home.root,
        &[
            "ssh",
            "demo",
            &home.prod,
            "--print",
            "--json",
            "--",
            "systemctl",
            "status",
            "nginx",
        ],
    );
    assert!(chosen.status.success(), "{}", stderr_text(&chosen));
    let raw = stdout_text(&chosen);
    assert!(!raw.contains("CSMAN_SSH_PW"));
    assert!(!raw.contains("askpass"));
    let value = stdout_json(&chosen);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["project"], "demo");
    assert_eq!(value["data"]["connection"], home.prod.as_str());
    assert_eq!(value["data"]["executed"], false);
    assert_eq!(
        value["data"]["command"],
        "ssh -p 2222 deploy@example.com systemctl status nginx"
    );

    let quoted = run(
        &home.root,
        &[
            "ssh",
            "demo",
            &home.prod.to_uppercase(),
            "--print",
            "--json",
            "--",
            "echo",
            "a b",
        ],
    );
    assert!(quoted.status.success());
    let value = stdout_json(&quoted);
    let expected = if cfg!(windows) {
        "ssh -p 2222 deploy@example.com echo \"a b\""
    } else {
        "ssh -p 2222 deploy@example.com echo 'a b'"
    };
    assert_eq!(value["data"]["command"], expected);

    let only = run(&home.root, &["ssh", "solo", "--print", "--json"]);
    assert!(only.status.success(), "{}", stderr_text(&only));
    let value = stdout_json(&only);
    assert_eq!(value["data"]["connection"], home.prod.as_str());
    assert_eq!(value["data"]["command"], "ssh -p 2222 deploy@example.com");

    let staging = run(&home.root, &["ssh", "demo", &home.staging, "--print"]);
    assert!(staging.status.success());
    assert_eq!(stdout_text(&staging), "ssh ops@stage.example.com\n");

    let ambiguous = run(&home.root, &["ssh", "demo", "--print", "--json"]);
    assert_eq!(ambiguous.status.code(), Some(1));
    let value = stdout_json(&ambiguous);
    assert_eq!(value["error"]["code"], "ambiguous_connection");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains(&home.prod));
    assert!(message.contains(&home.staging));

    let none = run(&home.root, &["ssh", "plain", "--print", "--json"]);
    assert_eq!(none.status.code(), Some(1));
    let value = stdout_json(&none);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("未关联任何连接")
    );

    let wrong = run(
        &home.root,
        &["ssh", "demo", "no-such-conn", "--print", "--json"],
    );
    assert_eq!(wrong.status.code(), Some(1));
    let value = stdout_json(&wrong);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("项目连接：")
    );

    let json_exec = run(&home.root, &["ssh", "solo", "--json"]);
    assert_eq!(json_exec.status.code(), Some(2));
    let value = stdout_json(&json_exec);
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--print")
    );
}

#[test]
fn secret_get_usage_and_missing_values() {
    let home = TempHome::with_fixture("secret");
    let pid = std::process::id();

    let empty = run(&home.root, &["secret", "get", "--json"]);
    assert_eq!(empty.status.code(), Some(2));
    let value = stdout_json(&empty);
    assert_eq!(value["error"]["code"], "usage");

    let incomplete = run(&home.root, &["secret", "get", "demo", "--json"]);
    assert_eq!(incomplete.status.code(), Some(2));
    let value = stdout_json(&incomplete);
    assert_eq!(value["error"]["code"], "usage");

    let conflict = run(
        &home.root,
        &[
            "secret",
            "get",
            "demo",
            "some-key",
            "--connection",
            &home.prod,
            "--json",
        ],
    );
    assert_eq!(conflict.status.code(), Some(2));
    let value = stdout_json(&conflict);
    assert_eq!(value["error"]["code"], "usage");

    let missing_key = format!("missing_key_{pid}");
    let missing = run(
        &home.root,
        &["secret", "get", "demo", &missing_key, "--json"],
    );
    assert_eq!(missing.status.code(), Some(1));
    let value = stdout_json(&missing);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "not_found");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains("项目「demo」没有已保存的密钥"));
    assert!(message.contains(&missing_key));

    let text_missing = run(&home.root, &["secret", "get", "demo", &missing_key]);
    assert_eq!(text_missing.status.code(), Some(1));
    assert_eq!(stdout_text(&text_missing), "");
    assert!(stderr_text(&text_missing).contains("错误："));

    let missing_project = run(
        &home.root,
        &["secret", "get", "no-such-project", "key", "--json"],
    );
    assert_eq!(missing_project.status.code(), Some(1));
    let value = stdout_json(&missing_project);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("未找到项目")
    );

    let missing_connection = run(
        &home.root,
        &[
            "secret",
            "get",
            "--connection",
            &format!("no_such_conn_{pid}"),
            "--json",
        ],
    );
    assert_eq!(missing_connection.status.code(), Some(1));
    let value = stdout_json(&missing_connection);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("未找到全局连接")
    );

    let no_password = run(
        &home.root,
        &["secret", "get", "--connection", &home.prod, "--json"],
    );
    assert_eq!(no_password.status.code(), Some(1));
    let value = stdout_json(&no_password);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("没有已保存的密码")
    );
}
