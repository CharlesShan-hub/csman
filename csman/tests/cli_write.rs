//! `csman-cli` 写命令集成测试：note / project / secret 增删改、`--dry-run`、
//! `--yes` 确认门槛、文件锁并发与密钥不外泄。全部使用临时 `CSMAN_HOME`；
//! 会写入系统凭据存储的用例使用带进程号的唯一项目名 / 键名，并在结束时清理。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

use serde_json::Value;

struct TempHome {
    root: PathBuf,
    alpha: String,
    beta: String,
    alpha_renamed: String,
    gamma: String,
    alpha_path: PathBuf,
    beta_path: PathBuf,
    gamma_path: PathBuf,
    note_file: PathBuf,
    note_content: &'static str,
    secret_cleanup: Vec<(String, String)>,
    connection_cleanup: Vec<String>,
}

impl TempHome {
    fn with_fixture(name: &str) -> Self {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("csman-cli-write-{name}-{pid}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let alpha_path = root.join("repo-alpha");
        let beta_path = root.join("repo-beta");
        let gamma_path = root.join("repo-gamma");
        for dir in [&alpha_path, &beta_path, &gamma_path] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let note_content = "第一行\n第二行\n";
        let note_file = root.join("note.md");
        std::fs::write(&note_file, note_content).unwrap();

        let key = format!("{}_{}", name.replace('-', "_"), pid);
        let alpha = format!("cli_{key}_a");
        let beta = format!("cli_{key}_b");
        let alpha_renamed = format!("cli_{key}_a2");
        let gamma = format!("cli_{key}_g");

        let quote = |text: &str| serde_json::to_string(text).unwrap();
        let projects = format!(
            "projects:
  - name: {alpha}
    path: {}
    group: 后端
    description: 初始描述
    default_script: build
    default_open: root
    opens:
      root: .
    scripts:
      build: echo build
      deploy: echo deploy
    databases:
      local:
        kind: postgres
        host: localhost
        database: app
        username: postgres
    secrets:
      existing_key: 已有描述
    notes:
      已有: 旧正文
  - name: {beta}
    path: {}
    scripts:
      only: echo only
",
            quote(&alpha_path.display().to_string()),
            quote(&beta_path.display().to_string()),
        );
        std::fs::write(root.join("projects.yaml"), projects).unwrap();
        let config = format!(
            "groups:\n  - 后端\ncollapsed_groups:\n  - 后端\nhidden_groups:\n  - 后端\nhidden_projects:\n  - {alpha}\n"
        );
        std::fs::write(root.join("config.yaml"), config).unwrap();
        std::fs::write(
            root.join("editors.yaml"),
            "editors:\n  code: code\n  cursor: cursor\n",
        )
        .unwrap();

        Self {
            root,
            alpha,
            beta,
            alpha_renamed,
            gamma,
            alpha_path,
            beta_path,
            gamma_path,
            note_file,
            note_content,
            secret_cleanup: Vec::new(),
            connection_cleanup: Vec::new(),
        }
    }

    fn track_secret(&mut self, project: &str, key: &str) {
        self.secret_cleanup
            .push((project.to_string(), key.to_string()));
    }

    fn track_connection_secret(&mut self, connection: &str) {
        self.connection_cleanup.push(connection.to_string());
    }

    fn projects_yaml(&self) -> Value {
        read_yaml(&self.root.join("projects.yaml"))
    }

    fn config_yaml(&self) -> Value {
        read_yaml(&self.root.join("config.yaml"))
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        for (project, key) in &self.secret_cleanup {
            let _ = Command::new(env!("CARGO_BIN_EXE_csman-cli"))
                .args(["secret", "remove", project, key, "--yes"])
                .env("CSMAN_HOME", &self.root)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        for connection in &self.connection_cleanup {
            let _ = Command::new(env!("CARGO_BIN_EXE_csman-cli"))
                .args(["secret", "remove", "--connection", connection, "--yes"])
                .env("CSMAN_HOME", &self.root)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn read_yaml(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_yaml::from_str(&text).unwrap_or(Value::Null)
}

fn project_entry<'a>(projects: &'a Value, name: &str) -> Option<&'a Value> {
    projects
        .get("projects")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(name))
}

fn project_field(home: &TempHome, project: &str, field: &str) -> Value {
    project_entry(&home.projects_yaml(), project)
        .and_then(|entry| entry.get(field).cloned())
        .unwrap_or(Value::Null)
}

fn config_strings(config: &Value, field: &str) -> Vec<String> {
    config
        .get(field)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_str(&stdout_text(output)).unwrap_or(Value::Null)
}

fn assert_ok(output: &Output, context: &str) -> Value {
    assert!(
        output.status.success(),
        "{context} 失败：code={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        stdout_text(output),
        stderr_text(output)
    );
    stdout_json(output)
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_csman-cli"))
        .args(args)
        .env("CSMAN_HOME", home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn run_stdin(home: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_csman-cli"))
        .args(args)
        .env("CSMAN_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn note_set_dry_run_file_and_stdin() {
    let home = TempHome::with_fixture("note-set");

    // dry-run 读 stdin 文件时不阻塞、不读取正文（结果无 bytes），也不写 YAML。
    let dry = run(
        &home.root,
        &[
            "note",
            "set",
            &home.alpha,
            "新备忘",
            "--file",
            "-",
            "--dry-run",
            "--json",
        ],
    );
    let value = assert_ok(&dry, "note set dry-run");
    assert_eq!(value["data"]["project"], home.alpha.as_str());
    assert_eq!(value["data"]["title"], "新备忘");
    assert_eq!(value["data"]["overwritten"], false);
    assert_eq!(value["data"]["dry_run"], true);
    assert!(value["data"].get("bytes").is_none());
    assert!(
        project_field(&home, &home.alpha, "notes")
            .get("新备忘")
            .is_none()
    );

    let missing = run(
        &home.root,
        &[
            "note",
            "set",
            &home.alpha,
            "新备忘",
            "--file",
            "no-such-note-file.md",
            "--dry-run",
            "--json",
        ],
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stdout_json(&missing)["error"]["code"], "io_error");

    let from_file = run(
        &home.root,
        &[
            "note",
            "set",
            &home.alpha,
            "新备忘",
            "--file",
            home.note_file.to_str().unwrap(),
            "--json",
        ],
    );
    let value = assert_ok(&from_file, "note set file");
    assert_eq!(value["data"]["overwritten"], false);
    assert_eq!(value["data"]["bytes"], home.note_content.len());
    assert_eq!(value["data"]["dry_run"], false);
    let notes = project_field(&home, &home.alpha, "notes");
    assert_eq!(notes["新备忘"], home.note_content);
    assert_eq!(notes["已有"], "旧正文");

    let show = run(&home.root, &["note", "show", &home.alpha, "新备忘"]);
    assert!(show.status.success());
    assert_eq!(stdout_text(&show), home.note_content);

    let overwrite = run_stdin(
        &home.root,
        &["note", "set", &home.alpha, "已有", "--file", "-", "--json"],
        "覆盖正文",
    );
    let value = assert_ok(&overwrite, "note set stdin");
    assert_eq!(value["data"]["overwritten"], true);
    assert_eq!(value["data"]["bytes"], "覆盖正文".len());
    assert_eq!(
        project_field(&home, &home.alpha, "notes")["已有"],
        "覆盖正文"
    );
}

#[test]
fn note_remove_requires_confirmation() {
    let home = TempHome::with_fixture("note-remove");

    let missing_yes = run(
        &home.root,
        &["note", "remove", &home.alpha, "已有", "--json"],
    );
    assert_eq!(missing_yes.status.code(), Some(3));
    let value = stdout_json(&missing_yes);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "confirmation_required");
    assert!(stderr_text(&missing_yes).contains("--yes"));
    assert!(
        project_field(&home, &home.alpha, "notes")
            .get("已有")
            .is_some()
    );

    let dry = run(
        &home.root,
        &["note", "remove", &home.alpha, "已有", "--dry-run", "--json"],
    );
    let value = assert_ok(&dry, "note remove dry-run");
    assert_eq!(value["data"]["dry_run"], true);
    assert!(
        project_field(&home, &home.alpha, "notes")
            .get("已有")
            .is_some()
    );

    let removed = run(
        &home.root,
        &["note", "remove", &home.alpha, "已有", "--yes"],
    );
    assert!(removed.status.success());
    assert!(stdout_text(&removed).contains("已移除"));
    assert!(
        project_field(&home, &home.alpha, "notes")
            .get("已有")
            .is_none()
    );

    let again = run(
        &home.root,
        &["note", "remove", &home.alpha, "已有", "--yes", "--json"],
    );
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(stdout_json(&again)["error"]["code"], "not_found");
}

#[test]
fn project_add_and_dry_run() {
    let home = TempHome::with_fixture("project-add");
    let gamma_path = home.gamma_path.to_str().unwrap();

    let dry = run(
        &home.root,
        &[
            "project",
            "add",
            &home.gamma,
            gamma_path,
            "--group",
            "前端",
            "--description",
            "新项目",
            "--dry-run",
            "--json",
        ],
    );
    let value = assert_ok(&dry, "project add dry-run");
    assert_eq!(value["data"]["project"], home.gamma.as_str());
    assert_eq!(value["data"]["group"], "前端");
    assert_eq!(value["data"]["group_registered"], true);
    assert_eq!(value["data"]["dry_run"], true);
    assert!(project_entry(&home.projects_yaml(), &home.gamma).is_none());
    assert!(!config_strings(&home.config_yaml(), "groups").contains(&"前端".into()));

    let missing_dir = run(
        &home.root,
        &[
            "project",
            "add",
            &home.gamma,
            home.root.join("no-such-dir").to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(missing_dir.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_dir)["error"]["code"], "write_error");
    assert!(stderr_text(&missing_dir).contains("目录不存在"));

    let reserved = run(
        &home.root,
        &[
            "project",
            "add",
            &home.gamma,
            gamma_path,
            "--group",
            "归档",
            "--json",
        ],
    );
    assert_eq!(reserved.status.code(), Some(1));
    assert_eq!(stdout_json(&reserved)["error"]["code"], "invalid_group");

    let added = run(
        &home.root,
        &[
            "project",
            "add",
            &home.gamma,
            gamma_path,
            "--group",
            "前端",
            "--description",
            "新项目",
            "--json",
        ],
    );
    let value = assert_ok(&added, "project add");
    assert_eq!(value["data"]["project"], home.gamma.as_str());
    assert_eq!(value["data"]["path"], home.gamma_path.display().to_string());
    assert_eq!(value["data"]["group_registered"], true);
    assert_eq!(value["data"]["dry_run"], false);
    let projects = home.projects_yaml();
    let entry = project_entry(&projects, &home.gamma).unwrap();
    assert_eq!(entry["path"], home.gamma_path.display().to_string());
    assert_eq!(entry["group"], "前端");
    assert_eq!(entry["description"], "新项目");
    assert!(config_strings(&home.config_yaml(), "groups").contains(&"前端".into()));

    let dup_name = run(
        &home.root,
        &["project", "add", &home.alpha, gamma_path, "--json"],
    );
    assert_eq!(dup_name.status.code(), Some(1));
    assert!(stderr_text(&dup_name).contains("项目名已存在"));

    let dup_path = run(
        &home.root,
        &[
            "project",
            "add",
            &format!("{}_x", home.gamma),
            home.alpha_path.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(dup_path.status.code(), Some(1));
    assert!(stderr_text(&dup_path).contains("该路径已注册"));
}

#[test]
fn project_edit_renames_and_migrates() {
    let mut home = TempHome::with_fixture("project-edit");
    let alpha = home.alpha.clone();
    let alpha_renamed = home.alpha_renamed.clone();
    home.track_secret(&alpha, "migrated_key");
    home.track_secret(&alpha_renamed, "migrated_key");

    let none = run(&home.root, &["project", "edit", &home.alpha, "--json"]);
    assert_eq!(none.status.code(), Some(2));
    assert_eq!(stdout_json(&none)["error"]["code"], "usage");

    let bad_script = run(
        &home.root,
        &[
            "project",
            "edit",
            &home.alpha,
            "--default-script",
            "missing",
            "--json",
        ],
    );
    assert_eq!(bad_script.status.code(), Some(1));
    let value = stdout_json(&bad_script);
    assert_eq!(value["error"]["code"], "not_found");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains("build") && message.contains("deploy"));

    let dry = run(
        &home.root,
        &[
            "project",
            "edit",
            &home.alpha,
            "--name",
            &home.alpha_renamed,
            "--description",
            "改后描述",
            "--default-script",
            "deploy",
            "--dry-run",
            "--json",
        ],
    );
    let value = assert_ok(&dry, "project edit dry-run");
    assert_eq!(value["data"]["renamed"], true);
    assert_eq!(value["data"]["name"], home.alpha_renamed.as_str());
    assert_eq!(value["data"]["default_script"], "deploy");
    assert_eq!(value["data"]["dry_run"], true);
    assert!(project_entry(&home.projects_yaml(), &home.alpha).is_some());
    assert!(project_entry(&home.projects_yaml(), &home.alpha_renamed).is_none());

    let reserved = run(
        &home.root,
        &["project", "edit", &home.alpha, "--group", "归档", "--json"],
    );
    assert_eq!(reserved.status.code(), Some(1));
    assert_eq!(stdout_json(&reserved)["error"]["code"], "invalid_group");

    let seeded = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "migrated_key",
            "--value-stdin",
            "--description",
            "迁移用",
            "--json",
        ],
        "迁移秘密",
    );
    assert_ok(&seeded, "seed secret");

    let renamed = run(
        &home.root,
        &[
            "project",
            "edit",
            &home.alpha,
            "--name",
            &home.alpha_renamed,
            "--description",
            "改后描述",
            "--default-script",
            "DEPLOY",
            "--group",
            "新组",
            "--json",
        ],
    );
    let value = assert_ok(&renamed, "project rename");
    assert_eq!(value["data"]["project"], home.alpha.as_str());
    assert_eq!(value["data"]["name"], home.alpha_renamed.as_str());
    assert_eq!(value["data"]["renamed"], true);
    assert_eq!(value["data"]["default_script"], "deploy");
    assert_eq!(value["data"]["description"], "改后描述");
    assert_eq!(value["data"]["group"], "新组");
    assert_eq!(value["data"]["group_registered"], true);
    assert_eq!(value["data"]["migrated_credentials"], 1);
    assert_eq!(value["data"]["dry_run"], false);

    let projects = home.projects_yaml();
    assert!(project_entry(&projects, &home.alpha).is_none());
    let entry = project_entry(&projects, &home.alpha_renamed).unwrap();
    assert_eq!(entry["description"], "改后描述");
    assert_eq!(entry["default_script"], "deploy");
    assert_eq!(entry["group"], "新组");
    assert_eq!(entry["notes"]["已有"], "旧正文");

    let config = home.config_yaml();
    assert!(config_strings(&config, "groups").contains(&"新组".into()));
    let hidden = config_strings(&config, "hidden_projects");
    assert!(hidden.contains(&home.alpha_renamed));
    assert!(!hidden.contains(&home.alpha));

    let got = run(
        &home.root,
        &[
            "secret",
            "get",
            &home.alpha_renamed,
            "migrated_key",
            "--json",
        ],
    );
    assert_eq!(
        assert_ok(&got, "secret after rename")["data"]["value"],
        "迁移秘密"
    );

    let conflict = run(
        &home.root,
        &[
            "project",
            "edit",
            &home.alpha_renamed,
            "--path",
            home.beta_path.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(conflict.status.code(), Some(1));
    assert!(stderr_text(&conflict).contains("该路径已注册"));

    let cleared = run(
        &home.root,
        &[
            "project",
            "edit",
            &home.alpha_renamed,
            "--group",
            "",
            "--description",
            "",
            "--default-script",
            "",
            "--json",
        ],
    );
    let value = assert_ok(&cleared, "project clear fields");
    assert_eq!(value["data"]["group"], "");
    assert_eq!(value["data"]["description"], "");
    assert!(value["data"]["default_script"].is_null());
    let projects = home.projects_yaml();
    let entry = project_entry(&projects, &home.alpha_renamed).unwrap();
    assert!(entry.get("group").is_none());
    assert!(entry.get("description").is_none());
    assert!(entry.get("default_script").is_none());

    let removed = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha_renamed,
            "migrated_key",
            "--yes",
            "--json",
        ],
    );
    assert_ok(&removed, "cleanup migrated secret");
}

#[test]
fn project_remove_requires_confirmation_and_keeps_files() {
    let home = TempHome::with_fixture("project-remove");

    let missing_yes = run(&home.root, &["project", "remove", &home.beta, "--json"]);
    assert_eq!(missing_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&missing_yes)["error"]["code"],
        "confirmation_required"
    );
    assert!(project_entry(&home.projects_yaml(), &home.beta).is_some());

    let dry = run(
        &home.root,
        &["project", "remove", &home.beta, "--dry-run", "--json"],
    );
    let value = assert_ok(&dry, "project remove dry-run");
    assert_eq!(value["data"]["dry_run"], true);
    assert!(project_entry(&home.projects_yaml(), &home.beta).is_some());

    let removed = run(
        &home.root,
        &["project", "remove", &home.beta, "--yes", "--json"],
    );
    let value = assert_ok(&removed, "project remove");
    assert_eq!(value["data"]["project"], home.beta.as_str());
    assert_eq!(value["data"]["dry_run"], false);
    assert!(project_entry(&home.projects_yaml(), &home.beta).is_none());
    assert!(home.beta_path.is_dir());

    let again = run(
        &home.root,
        &["project", "remove", &home.beta, "--yes", "--json"],
    );
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(stdout_json(&again)["error"]["code"], "not_found");
}

#[test]
fn secret_set_and_remove() {
    let mut home = TempHome::with_fixture("secret");
    let alpha = home.alpha.clone();
    home.track_secret(&alpha, "api_key");
    home.track_secret(&alpha, "db:local");
    home.track_secret(&alpha, "existing_key");

    let no_stdin_flag = run_stdin(
        &home.root,
        &["secret", "set", &home.alpha, "api_key", "--json"],
        "",
    );
    assert_eq!(no_stdin_flag.status.code(), Some(2));
    assert_eq!(stdout_json(&no_stdin_flag)["error"]["code"], "usage");

    // dry-run 不读取 stdin（空 stdin 也不会报空值），不写 YAML、不写凭据。
    let dry = run(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "api_key",
            "--value-stdin",
            "--description",
            "API 密钥",
            "--dry-run",
            "--json",
        ],
    );
    let value = assert_ok(&dry, "secret set dry-run");
    assert_eq!(value["data"]["kind"], "secret");
    assert_eq!(value["data"]["description"], "API 密钥");
    assert_eq!(value["data"]["dry_run"], true);
    assert!(
        project_field(&home, &home.alpha, "secrets")
            .get("api_key")
            .is_none()
    );

    let set_plain = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "api_key",
            "--value-stdin",
            "--description",
            "API 密钥",
            "--json",
        ],
        "super-secret-value\n",
    );
    let value = assert_ok(&set_plain, "secret set");
    assert_eq!(value["data"]["kind"], "secret");
    assert_eq!(value["data"]["description"], "API 密钥");
    assert_eq!(value["data"]["dry_run"], false);
    for text in [stdout_text(&set_plain), stderr_text(&set_plain)] {
        assert!(!text.contains("super-secret-value"));
    }
    assert_eq!(
        project_field(&home, &home.alpha, "secrets")["api_key"],
        "API 密钥"
    );

    let read = run(
        &home.root,
        &["secret", "get", &home.alpha, "api_key", "--json"],
    );
    assert_eq!(
        assert_ok(&read, "secret get")["data"]["value"],
        "super-secret-value"
    );

    let rotate = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "api_key",
            "--value-stdin",
            "--json",
        ],
        "rotated\r\n",
    );
    let value = assert_ok(&rotate, "secret rotate");
    assert_eq!(value["data"]["description"], "API 密钥");
    let read = run(
        &home.root,
        &["secret", "get", &home.alpha, "api_key", "--json"],
    );
    assert_eq!(
        assert_ok(&read, "secret get rotated")["data"]["value"],
        "rotated"
    );

    let existing = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "existing_key",
            "--value-stdin",
            "--json",
        ],
        "existing-value\n",
    );
    assert_eq!(
        assert_ok(&existing, "existing key set")["data"]["description"],
        "已有描述"
    );

    let text_set = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "existing_key",
            "--value-stdin",
        ],
        "another-value\n",
    );
    assert!(text_set.status.success());
    assert!(!stdout_text(&text_set).contains("another-value"));

    let empty = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "empty_key",
            "--value-stdin",
            "--json",
        ],
        "\n",
    );
    assert_eq!(empty.status.code(), Some(1));
    assert_eq!(stdout_json(&empty)["error"]["code"], "invalid_value");

    let db_dry = run(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "db:local",
            "--value-stdin",
            "--dry-run",
            "--json",
        ],
    );
    let value = assert_ok(&db_dry, "db secret dry-run");
    assert_eq!(value["data"]["kind"], "database");
    assert_eq!(value["data"]["database"], "local");
    assert_eq!(value["data"]["dry_run"], true);

    let db_desc = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "db:local",
            "--value-stdin",
            "--description",
            "x",
            "--json",
        ],
        "pg\n",
    );
    assert_eq!(db_desc.status.code(), Some(2));
    assert_eq!(stdout_json(&db_desc)["error"]["code"], "usage");

    let db_missing = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "db:missing",
            "--value-stdin",
            "--json",
        ],
        "pg\n",
    );
    assert_eq!(db_missing.status.code(), Some(1));
    assert_eq!(stdout_json(&db_missing)["error"]["code"], "not_found");

    let db_bad_key = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "db:",
            "--value-stdin",
            "--json",
        ],
        "pg\n",
    );
    assert_eq!(db_bad_key.status.code(), Some(2));

    let db_set = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "db:local",
            "--value-stdin",
            "--json",
        ],
        "pg-pass\n",
    );
    let value = assert_ok(&db_set, "db set");
    assert_eq!(value["data"]["kind"], "database");
    assert_eq!(value["data"]["database"], "local");
    assert!(
        project_field(&home, &home.alpha, "secrets")
            .get("db:local")
            .is_none()
    );
    let db_read = run(
        &home.root,
        &["secret", "get", &home.alpha, "db:local", "--json"],
    );
    assert_eq!(assert_ok(&db_read, "db get")["data"]["value"], "pg-pass");

    let no_yes = run(
        &home.root,
        &["secret", "remove", &home.alpha, "api_key", "--json"],
    );
    assert_eq!(no_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&no_yes)["error"]["code"],
        "confirmation_required"
    );

    let dry_remove = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha,
            "api_key",
            "--dry-run",
            "--json",
        ],
    );
    assert_eq!(
        assert_ok(&dry_remove, "secret remove dry-run")["data"]["dry_run"],
        true
    );
    let still = run(
        &home.root,
        &["secret", "get", &home.alpha, "api_key", "--json"],
    );
    assert_eq!(assert_ok(&still, "still there")["data"]["value"], "rotated");

    let removed = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha,
            "api_key",
            "--yes",
            "--json",
        ],
    );
    let value = assert_ok(&removed, "secret remove");
    assert_eq!(value["data"]["kind"], "secret");
    assert_eq!(value["data"]["dry_run"], false);
    assert!(!stdout_text(&removed).contains("rotated"));
    assert!(
        project_field(&home, &home.alpha, "secrets")
            .get("api_key")
            .is_none()
    );
    let gone = run(
        &home.root,
        &["secret", "get", &home.alpha, "api_key", "--json"],
    );
    assert_eq!(gone.status.code(), Some(1));
    assert_eq!(stdout_json(&gone)["error"]["code"], "not_found");

    let db_removed = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha,
            "db:local",
            "--yes",
            "--json",
        ],
    );
    let value = assert_ok(&db_removed, "db remove");
    assert_eq!(value["data"]["kind"], "database");
    assert_eq!(value["data"]["database"], "local");
    let db_gone = run(
        &home.root,
        &["secret", "get", &home.alpha, "db:local", "--json"],
    );
    assert_eq!(db_gone.status.code(), Some(1));

    let yaml_only = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha,
            "existing_key",
            "--yes",
            "--json",
        ],
    );
    assert_ok(&yaml_only, "remove yaml entry");
    assert!(
        project_field(&home, &home.alpha, "secrets")
            .get("existing_key")
            .is_none()
    );

    let missing = run(
        &home.root,
        &[
            "secret",
            "remove",
            &home.alpha,
            "never_key",
            "--yes",
            "--json",
        ],
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stdout_json(&missing)["error"]["code"], "not_found");
}

#[test]
fn concurrent_note_writes_are_serialized() {
    let home = TempHome::with_fixture("concurrent");
    let mut children: Vec<Child> = Vec::new();
    for index in 0..6 {
        let title = format!("并发{index}");
        let content = format!("并发正文{index}");
        let file = home.root.join(format!("concurrent-{index}.md"));
        std::fs::write(&file, &content).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_csman-cli"))
            .args([
                "note",
                "set",
                &home.alpha,
                &title,
                "--file",
                file.to_str().unwrap(),
                "--json",
            ])
            .env("CSMAN_HOME", &home.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        children.push(child);
    }
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert_ok(&output, "concurrent note set");
    }

    let notes = project_field(&home, &home.alpha, "notes");
    for index in 0..6 {
        let key = format!("并发{index}");
        let expected = format!("并发正文{index}");
        assert_eq!(notes[key.as_str()], expected.as_str());
    }
    assert_eq!(notes["已有"], "旧正文");
    assert!(home.root.join(".lock").exists());
}

#[test]
fn language_list_and_set_recover_and_preserve_config() {
    let home = TempHome::with_fixture("language");

    let listed = assert_ok(
        &run(&home.root, &["language", "list", "--json"]),
        "language list",
    );
    assert_eq!(listed["ok"], true);
    assert_eq!(listed["data"]["current"], "zh-CN");
    let locales = listed["data"]["locales"].as_array().unwrap();
    assert_eq!(locales.len(), 2);
    assert_eq!(locales[0]["code"], "en-US");
    assert_eq!(locales[0]["native_name"], "English");
    assert_eq!(locales[0]["current"], false);
    assert_eq!(locales[1]["code"], "zh-CN");
    assert_eq!(locales[1]["native_name"], "简体中文");
    assert_eq!(locales[1]["current"], true);

    // 支持大小写 / 主标签；写回 language 且保留 config 其它字段
    let switched = assert_ok(
        &run(&home.root, &["language", "set", "en", "--json"]),
        "set en",
    );
    assert_eq!(switched["data"]["code"], "en-US");
    assert_eq!(switched["data"]["native_name"], "English");
    assert_eq!(switched["data"]["saved"], true);
    assert_eq!(home.config_yaml()["language"], "en-US");
    assert_eq!(config_strings(&home.config_yaml(), "groups"), vec!["后端"]);
    assert!(config_strings(&home.config_yaml(), "hidden_projects").contains(&home.alpha));

    // 下次启动 CLI 输出跟随配置切换为英文
    let listed_en = assert_ok(
        &run(&home.root, &["language", "list", "--json"]),
        "language list en",
    );
    assert_eq!(listed_en["data"]["current"], "en-US");
    let text = run(&home.root, &["language", "list"]);
    assert!(text.status.success());
    let text_out = stdout_text(&text);
    assert!(
        text_out.contains("Current interface language: en-US"),
        "{text_out}"
    );
    assert!(text_out.contains("简体中文"), "{text_out}");

    // 也接受本名；切回中文
    let back = assert_ok(
        &run(&home.root, &["language", "set", "简体中文", "--json"]),
        "set zh",
    );
    assert_eq!(back["data"]["code"], "zh-CN");
    assert_eq!(home.config_yaml()["language"], "zh-CN");

    // 不支持的语言：业务失败 + invalid_language，不覆盖原配置
    let bad = run(&home.root, &["language", "set", "xx-YY", "--json"]);
    assert_eq!(bad.status.code(), Some(1));
    let err = stdout_json(&bad);
    assert_eq!(err["ok"], false);
    assert_eq!(err["error"]["code"], "invalid_language");
    assert_eq!(home.config_yaml()["language"], "zh-CN");
}

#[test]
fn setting_list_and_set_roundtrip() {
    let home = TempHome::with_fixture("setting-cmd");

    let listed = assert_ok(
        &run(&home.root, &["setting", "list", "--json"]),
        "setting list",
    );
    assert_eq!(listed["data"]["language"], "zh-CN");
    assert_eq!(listed["data"]["appearance"], "dark");
    assert_eq!(listed["data"]["proxy"], Value::Null);
    assert_eq!(listed["data"]["editor"], "code");
    let options = &listed["data"]["options"];
    assert_eq!(
        config_strings(options, "appearances"),
        vec!["dark", "light", "system"]
    );
    assert_eq!(config_strings(options, "editors"), vec!["code", "cursor"]);
    let terminals = config_strings(options, "terminals");
    assert!(!terminals.is_empty());
    let languages = options["languages"].as_array().unwrap();
    assert!(languages.iter().any(|item| item["code"] == "en-US"));
    let themes = options["themes"].as_array().unwrap();
    let dark_theme = themes
        .iter()
        .find(|item| item["mode"] == "dark")
        .unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string();
    let light_theme = themes
        .iter()
        .find(|item| item["mode"] == "light")
        .unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!listed["data"]["effective_theme"].as_str().unwrap().is_empty());

    let list_text = run(&home.root, &["setting", "list"]);
    assert!(list_text.status.success());
    let list_out = stdout_text(&list_text);
    assert!(list_out.contains("语言：zh-CN"), "{list_out}");
    assert!(list_out.contains("外观：dark"), "{list_out}");

    // dry-run 不写盘
    let dry = assert_ok(
        &run(
            &home.root,
            &["setting", "set", "language", "en-US", "--dry-run", "--json"],
        ),
        "setting dry-run",
    );
    assert_eq!(dry["data"]["key"], "language");
    assert_eq!(dry["data"]["value"], "en-US");
    assert_eq!(dry["data"]["previous"], "zh-CN");
    assert_eq!(dry["data"]["dry_run"], true);
    assert_eq!(home.config_yaml()["language"], Value::Null);

    let switched = assert_ok(
        &run(&home.root, &["setting", "set", "language", "en-US", "--json"]),
        "setting set language",
    );
    assert_eq!(switched["data"]["dry_run"], false);
    assert_eq!(switched["data"]["previous"], "zh-CN");
    assert_eq!(home.config_yaml()["language"], "en-US");

    // 后续命令文本输出跟随新语言
    let text_switch = run(&home.root, &["setting", "set", "appearance", "light"]);
    assert!(text_switch.status.success());
    let switch_out = stdout_text(&text_switch);
    assert!(switch_out.contains("Set appearance to light"), "{switch_out}");
    assert_eq!(home.config_yaml()["appearance"], "light");

    // 主题模式必须与外观一致
    let mismatch = run(
        &home.root,
        &["setting", "set", "theme", dark_theme.as_str(), "--json"],
    );
    assert_eq!(mismatch.status.code(), Some(1));
    assert_eq!(stdout_json(&mismatch)["error"]["code"], "invalid_value");
    assert_eq!(home.config_yaml()["theme"], Value::Null);
    let themed = assert_ok(
        &run(
            &home.root,
            &["setting", "set", "theme", light_theme.as_str(), "--json"],
        ),
        "setting set theme",
    );
    assert_eq!(themed["data"]["value"], light_theme.as_str());
    assert_eq!(home.config_yaml()["theme"], light_theme.as_str());
    let reset_theme = assert_ok(
        &run(&home.root, &["setting", "set", "theme", "default", "--json"]),
        "setting reset theme",
    );
    assert_eq!(reset_theme["data"]["value"], Value::Null);
    assert_eq!(home.config_yaml()["theme"], Value::Null);

    let bad_appearance = run(&home.root, &["setting", "set", "appearance", "neon", "--json"]);
    assert_eq!(bad_appearance.status.code(), Some(1));
    assert_eq!(stdout_json(&bad_appearance)["error"]["code"], "invalid_value");

    let proxy = assert_ok(
        &run(
            &home.root,
            &["setting", "set", "proxy", "http://127.0.0.1:7890", "--json"],
        ),
        "setting set proxy",
    );
    assert_eq!(proxy["data"]["value"], "http://127.0.0.1:7890");
    assert_eq!(home.config_yaml()["proxy"], "http://127.0.0.1:7890");
    let bad_proxy = run(
        &home.root,
        &["setting", "set", "proxy", "ftp://proxy.example", "--json"],
    );
    assert_eq!(bad_proxy.status.code(), Some(1));
    assert_eq!(stdout_json(&bad_proxy)["error"]["code"], "invalid_value");
    assert_eq!(home.config_yaml()["proxy"], "http://127.0.0.1:7890");
    let reset_proxy = assert_ok(
        &run(&home.root, &["setting", "set", "proxy", "default", "--json"]),
        "setting reset proxy",
    );
    assert_eq!(reset_proxy["data"]["value"], Value::Null);
    assert_eq!(home.config_yaml()["proxy"], Value::Null);

    let editor = assert_ok(
        &run(&home.root, &["setting", "set", "editor", "CURSOR", "--json"]),
        "setting set editor",
    );
    assert_eq!(editor["data"]["value"], "cursor");
    assert_eq!(home.config_yaml()["editor"], "cursor");
    let bad_editor = run(&home.root, &["setting", "set", "editor", "vim", "--json"]);
    assert_eq!(bad_editor.status.code(), Some(1));
    assert_eq!(stdout_json(&bad_editor)["error"]["code"], "invalid_value");
    assert_eq!(home.config_yaml()["editor"], "cursor");
    let reset_editor = assert_ok(
        &run(&home.root, &["setting", "set", "editor", "default", "--json"]),
        "setting reset editor",
    );
    assert_eq!(reset_editor["data"]["value"], Value::Null);
    assert_eq!(home.config_yaml()["editor"], Value::Null);

    let terminal = assert_ok(
        &run(
            &home.root,
            &[
                "setting",
                "set",
                "terminal",
                terminals[0].to_uppercase().as_str(),
                "--json",
            ],
        ),
        "setting set terminal",
    );
    assert_eq!(terminal["data"]["value"], terminals[0].as_str());
    assert_eq!(home.config_yaml()["terminal"], terminals[0].as_str());
    let bad_terminal = run(
        &home.root,
        &["setting", "set", "terminal", "nonexistent", "--json"],
    );
    assert_eq!(bad_terminal.status.code(), Some(1));
    assert_eq!(stdout_json(&bad_terminal)["error"]["code"], "invalid_value");
    let reset_terminal = assert_ok(
        &run(
            &home.root,
            &["setting", "set", "terminal", "default", "--json"],
        ),
        "setting reset terminal",
    );
    assert_eq!(reset_terminal["data"]["value"], Value::Null);
    assert_eq!(home.config_yaml()["terminal"], Value::Null);

    let unknown = run(&home.root, &["setting", "set", "foo", "bar", "--json"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(stdout_json(&unknown)["error"]["code"], "usage");

    let reset_language = assert_ok(
        &run(&home.root, &["setting", "set", "language", "default", "--json"]),
        "setting reset language",
    );
    assert_eq!(reset_language["data"]["value"], Value::Null);
    assert_eq!(home.config_yaml()["language"], Value::Null);
    let back_zh = run(&home.root, &["setting", "list"]);
    assert!(back_zh.status.success());
    assert!(stdout_text(&back_zh).contains("语言：zh-CN"));
}

#[test]
fn group_commands_roundtrip() {
    let home = TempHome::with_fixture("group-cmd");

    let listed = assert_ok(&run(&home.root, &["group", "list", "--json"]), "group list");
    let groups = listed["data"]["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["name"], "后端");
    assert_eq!(groups[0]["count"], 1);
    assert_eq!(groups[0]["collapsed"], true);
    assert_eq!(groups[0]["hidden"], true);
    assert_eq!(listed["data"]["ungrouped_count"], 1);
    assert_eq!(listed["data"]["archive_count"], 0);
    let list_text = run(&home.root, &["group", "list"]);
    assert!(list_text.status.success());
    let list_out = stdout_text(&list_text);
    assert!(list_out.contains("后端（1 个项目；折叠=1 隐藏=1）"), "{list_out}");
    assert!(list_out.contains("未分组：1 个项目"), "{list_out}");
    assert!(list_out.contains("归档分组：0 个项目"), "{list_out}");

    let added = assert_ok(&run(&home.root, &["group", "add", "前端", "--json"]), "group add");
    assert_eq!(added["data"]["group"], "前端");
    assert_eq!(added["data"]["added"], true);
    assert!(config_strings(&home.config_yaml(), "groups").iter().any(|value| value == "前端"));
    let dup = run(&home.root, &["group", "add", "前端", "--json"]);
    assert_eq!(dup.status.code(), Some(1));
    assert_eq!(stdout_json(&dup)["error"]["code"], "already_exists");
    let archive = run(&home.root, &["group", "add", "归档", "--json"]);
    assert_eq!(archive.status.code(), Some(1));
    assert_eq!(stdout_json(&archive)["error"]["code"], "invalid_group");

    // dry-run 改名不写盘
    let rename_dry = assert_ok(
        &run(
            &home.root,
            &["group", "rename", "后端", "服务端", "--dry-run", "--json"],
        ),
        "group rename dry-run",
    );
    assert_eq!(rename_dry["data"]["renamed"], true);
    assert_eq!(rename_dry["data"]["projects"], 1);
    assert_eq!(rename_dry["data"]["dry_run"], true);
    assert!(config_strings(&home.config_yaml(), "groups").iter().any(|value| value == "后端"));
    assert_eq!(project_field(&home, &home.alpha, "group"), "后端");

    let renamed = assert_ok(
        &run(&home.root, &["group", "rename", "后端", "服务端", "--json"]),
        "group rename",
    );
    assert_eq!(renamed["data"]["group"], "后端");
    assert_eq!(renamed["data"]["new_name"], "服务端");
    assert_eq!(renamed["data"]["projects"], 1);
    assert_eq!(project_field(&home, &home.alpha, "group"), "服务端");
    let config = home.config_yaml();
    let groups_cfg = config_strings(&config, "groups");
    assert!(groups_cfg.iter().any(|value| value == "前端"));
    assert!(groups_cfg.iter().any(|value| value == "服务端"));
    assert!(!groups_cfg.iter().any(|value| value == "后端"));
    assert!(config_strings(&config, "collapsed_groups").iter().any(|value| value == "服务端"));
    assert!(config_strings(&config, "hidden_groups").iter().any(|value| value == "服务端"));

    let missing = run(
        &home.root,
        &["group", "rename", "不存在", "新名", "--json"],
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stdout_json(&missing)["error"]["code"], "not_found");
    let conflict = run(
        &home.root,
        &["group", "rename", "服务端", "前端", "--json"],
    );
    assert_eq!(conflict.status.code(), Some(1));
    assert_eq!(stdout_json(&conflict)["error"]["code"], "already_exists");

    let no_yes = run(&home.root, &["group", "remove", "前端", "--json"]);
    assert_eq!(no_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&no_yes)["error"]["code"],
        "confirmation_required"
    );
    let remove_dry = assert_ok(
        &run(
            &home.root,
            &["group", "remove", "前端", "--dry-run", "--json"],
        ),
        "group remove dry-run",
    );
    assert_eq!(remove_dry["data"]["projects"], 0);
    assert_eq!(remove_dry["data"]["dry_run"], true);
    assert!(config_strings(&home.config_yaml(), "groups").iter().any(|value| value == "前端"));
    let removed = assert_ok(
        &run(&home.root, &["group", "remove", "前端", "--yes", "--json"]),
        "group remove",
    );
    assert_eq!(removed["data"]["projects"], 0);
    assert!(!config_strings(&home.config_yaml(), "groups").iter().any(|value| value == "前端"));

    let dissolved = assert_ok(
        &run(&home.root, &["group", "remove", "服务端", "--yes", "--json"]),
        "group dissolve",
    );
    assert_eq!(dissolved["data"]["projects"], 1);
    assert!(
        project_field(&home, &home.alpha, "group")
            .as_str()
            .unwrap_or("")
            .is_empty()
    );
    let after = assert_ok(
        &run(&home.root, &["group", "list", "--json"]),
        "group list after",
    );
    assert!(after["data"]["groups"].as_array().unwrap().is_empty());
    assert_eq!(after["data"]["ungrouped_count"], 2);
    let config = home.config_yaml();
    assert!(!config_strings(&config, "collapsed_groups").iter().any(|value| value == "服务端"));
    assert!(!config_strings(&config, "hidden_groups").iter().any(|value| value == "服务端"));

    let archive = run(
        &home.root,
        &["group", "remove", "归档", "--yes", "--json"],
    );
    assert_eq!(archive.status.code(), Some(1));
    assert_eq!(stdout_json(&archive)["error"]["code"], "invalid_group");
    let missing = run(
        &home.root,
        &["group", "remove", "不存在", "--yes", "--json"],
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stdout_json(&missing)["error"]["code"], "not_found");
}

#[test]
fn resource_commands_roundtrip() {
    let home = TempHome::with_fixture("resource-cmd");
    let conn = format!("{}_srv", home.alpha);
    let conn2 = format!("{}_srv2", home.alpha);

    // 列出已有资源
    let listed = assert_ok(
        &run(
            &home.root,
            &["resource", "list", "--project", &home.alpha, "--json"],
        ),
        "resource list",
    );
    assert_eq!(listed["data"]["project"], home.alpha.as_str());
    assert_eq!(listed["data"]["kind"], Value::Null);
    let items = listed["data"]["items"].as_array().unwrap();
    assert!(items.iter().any(|item| item["type"] == "database"
        && item["name"] == "local"
        && item["kind"] == "postgres"));
    assert!(items.iter().any(|item| item["type"] == "open"
        && item["name"] == "root"
        && item["dir"] == "."
        && item["default"] == true));
    assert!(items.iter().any(|item| item["type"] == "script"
        && item["name"] == "build"
        && item["default"] == true));
    assert!(items.iter().any(|item| item["type"] == "script"
        && item["name"] == "deploy"
        && item["default"] == false));

    let scripts_text = run(
        &home.root,
        &["resource", "list", "--project", &home.alpha, "--kind", "script"],
    );
    assert!(scripts_text.status.success());
    let scripts_out = stdout_text(&scripts_text);
    assert!(scripts_out.contains("build"), "{scripts_out}");
    assert!(scripts_out.contains("[默认]"), "{scripts_out}");

    let conns = assert_ok(
        &run(
            &home.root,
            &["resource", "list", "--kind", "connections", "--json"],
        ),
        "resource list connections",
    );
    assert!(conns["data"]["items"].as_array().unwrap().is_empty());
    let no_project = run(
        &home.root,
        &["resource", "list", "--kind", "site", "--json"],
    );
    assert_eq!(no_project.status.code(), Some(2));
    assert_eq!(stdout_json(&no_project)["error"]["code"], "usage");

    // 新增全局连接并关联项目
    let added_conn = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "connection",
                &conn,
                "--host",
                "10.0.0.1",
                "--port",
                "2222",
                "--user",
                "root",
                "--project",
                &home.alpha,
                "--json",
            ],
        ),
        "resource add connection",
    );
    assert_eq!(added_conn["data"]["kind"], "connection");
    assert_eq!(added_conn["data"]["name"], conn.as_str());
    assert_eq!(added_conn["data"]["project"], home.alpha.as_str());
    assert_eq!(added_conn["data"]["operation"], "add");
    assert_eq!(added_conn["data"]["dry_run"], false);
    let connections = read_yaml(&home.root.join("connections.yaml"));
    assert_eq!(connections["connections"][conn.as_str()]["host"], "10.0.0.1");
    assert_eq!(connections["connections"][conn.as_str()]["port"], "2222");
    assert_eq!(connections["connections"][conn.as_str()]["user"], "root");
    assert_eq!(
        project_field(&home, &home.alpha, "connections"),
        serde_json::json!([conn.as_str()])
    );
    let dup_conn = run(
        &home.root,
        &[
            "resource",
            "add",
            "connection",
            &conn,
            "--host",
            "10.0.0.2",
            "--json",
        ],
    );
    assert_eq!(dup_conn.status.code(), Some(1));
    assert_eq!(stdout_json(&dup_conn)["error"]["code"], "already_exists");
    let missing_host = run(
        &home.root,
        &["resource", "add", "connection", "other_srv", "--user", "root", "--json"],
    );
    assert_eq!(missing_host.status.code(), Some(2));
    assert_eq!(stdout_json(&missing_host)["error"]["code"], "usage");

    // 站点、隧道、数据库、打开方式、脚本
    let add_site = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "site",
                "docs",
                "--project",
                &home.alpha,
                "--url",
                "https://doc.example",
                "--description",
                "文档",
                "--json",
            ],
        ),
        "resource add site",
    );
    assert_eq!(add_site["data"]["kind"], "site");
    let sites = project_field(&home, &home.alpha, "sites");
    assert_eq!(sites["docs"]["url"], "https://doc.example");
    assert_eq!(sites["docs"]["description"], "文档");

    let dry_site = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "site",
                "preview",
                "--project",
                &home.alpha,
                "--url",
                "https://preview.example",
                "--dry-run",
                "--json",
            ],
        ),
        "resource add site dry-run",
    );
    assert_eq!(dry_site["data"]["dry_run"], true);
    assert!(
        project_field(&home, &home.alpha, "sites")
            .get("preview")
            .is_none()
    );
    let dup_site = run(
        &home.root,
        &[
            "resource",
            "add",
            "site",
            "docs",
            "--project",
            &home.alpha,
            "--url",
            "https://dup.example",
            "--json",
        ],
    );
    assert_eq!(dup_site.status.code(), Some(1));
    assert_eq!(stdout_json(&dup_site)["error"]["code"], "already_exists");
    let missing_url = run(
        &home.root,
        &["resource", "add", "site", "bad", "--project", &home.alpha, "--json"],
    );
    assert_eq!(missing_url.status.code(), Some(2));
    assert_eq!(stdout_json(&missing_url)["error"]["code"], "usage");

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "tunnel",
                "db",
                "--project",
                &home.alpha,
                "--config",
                "ssh -L 5432:localhost:5432 jump",
                "--json",
            ],
        ),
        "resource add tunnel",
    );
    assert_eq!(
        project_field(&home, &home.alpha, "tunnels")["db"],
        "ssh -L 5432:localhost:5432 jump"
    );

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "database",
                "analytics",
                "--project",
                &home.alpha,
                "--db-kind",
                "mysql",
                "--host",
                "db.example",
                "--port",
                "3306",
                "--database",
                "stats",
                "--user",
                "reader",
                "--note",
                "只读",
                "--json",
            ],
        ),
        "resource add database",
    );
    let databases = project_field(&home, &home.alpha, "databases");
    assert_eq!(databases["analytics"]["kind"], "mysql");
    assert_eq!(databases["analytics"]["host"], "db.example");
    assert_eq!(databases["analytics"]["port"], "3306");
    assert_eq!(databases["analytics"]["database"], "stats");
    assert_eq!(databases["analytics"]["username"], "reader");
    assert_eq!(databases["analytics"]["note"], "只读");

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "open",
                "web",
                "--project",
                &home.alpha,
                "--editor",
                "code",
                "--dir",
                "web",
                "--json",
            ],
        ),
        "resource add open",
    );
    let opens = project_field(&home, &home.alpha, "opens");
    assert_eq!(opens["web"]["editor"], "code");
    assert_eq!(opens["web"]["dir"], "web");

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "script",
                "lint",
                "--project",
                &home.alpha,
                "--cmd",
                "cargo clippy",
                "--description",
                "静态检查",
                "--json",
            ],
        ),
        "resource add script",
    );
    let scripts = project_field(&home, &home.alpha, "scripts");
    assert_eq!(scripts["lint"]["cmd"], "cargo clippy");
    assert_eq!(scripts["lint"]["description"], "静态检查");
    let dup_script = run(
        &home.root,
        &[
            "resource",
            "add",
            "script",
            "lint",
            "--project",
            &home.alpha,
            "--cmd",
            "echo dup",
            "--json",
        ],
    );
    assert_eq!(dup_script.status.code(), Some(1));
    assert_eq!(stdout_json(&dup_script)["error"]["code"], "already_exists");
    let missing_cmd = run(
        &home.root,
        &["resource", "add", "script", "docs", "--project", &home.alpha, "--json"],
    );
    assert_eq!(missing_cmd.status.code(), Some(2));
    assert_eq!(stdout_json(&missing_cmd)["error"]["code"], "usage");

    // 编辑与改名
    let edited_site = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "edit",
                "site",
                "docs",
                "--project",
                &home.alpha,
                "--new-name",
                "portal",
                "--url",
                "https://portal.example",
                "--json",
            ],
        ),
        "resource edit site",
    );
    assert_eq!(edited_site["data"]["operation"], "rename");
    assert_eq!(edited_site["data"]["name"], "portal");
    assert_eq!(edited_site["data"]["old_name"], "docs");
    let sites = project_field(&home, &home.alpha, "sites");
    assert!(sites.get("docs").is_none());
    assert_eq!(sites["portal"]["url"], "https://portal.example");
    assert_eq!(sites["portal"]["description"], "文档");

    let edited_open = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "edit",
                "open",
                "root",
                "--project",
                &home.alpha,
                "--new-name",
                "main",
                "--dir",
                "src",
                "--json",
            ],
        ),
        "resource edit open",
    );
    assert_eq!(edited_open["data"]["operation"], "rename");
    let opens = project_field(&home, &home.alpha, "opens");
    assert!(opens.get("root").is_none());
    assert_eq!(opens["main"], "src");
    assert_eq!(project_field(&home, &home.alpha, "default_open"), "main");

    let edited_db = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "edit",
                "database",
                "local",
                "--project",
                &home.alpha,
                "--new-name",
                "local2",
                "--host",
                "db2.local",
                "--json",
            ],
        ),
        "resource edit database",
    );
    assert_eq!(edited_db["data"]["operation"], "rename");
    let databases = project_field(&home, &home.alpha, "databases");
    assert!(databases.get("local").is_none());
    assert_eq!(databases["local2"]["kind"], "postgres");
    assert_eq!(databases["local2"]["host"], "db2.local");
    assert_eq!(databases["local2"]["database"], "app");
    assert_eq!(databases["local2"]["username"], "postgres");

    let edited_conn = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "edit",
                "connection",
                &conn,
                "--new-name",
                &conn2,
                "--user",
                "admin",
                "--json",
            ],
        ),
        "resource edit connection",
    );
    assert_eq!(edited_conn["data"]["operation"], "rename");
    assert_eq!(edited_conn["data"]["name"], conn2.as_str());
    assert_eq!(edited_conn["data"]["old_name"], conn.as_str());
    let connections = read_yaml(&home.root.join("connections.yaml"));
    assert!(connections["connections"].get(conn.as_str()).is_none());
    assert_eq!(connections["connections"][conn2.as_str()]["host"], "10.0.0.1");
    assert_eq!(connections["connections"][conn2.as_str()]["port"], "2222");
    assert_eq!(connections["connections"][conn2.as_str()]["user"], "admin");
    assert_eq!(
        project_field(&home, &home.alpha, "connections"),
        serde_json::json!([conn2.as_str()])
    );

    let edited_script = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "edit",
                "script",
                "lint",
                "--project",
                &home.alpha,
                "--cmd",
                "cargo clippy --all-targets",
                "--json",
            ],
        ),
        "resource edit script",
    );
    assert_eq!(edited_script["data"]["operation"], "edit");
    assert_eq!(edited_script["data"]["name"], "lint");
    let scripts = project_field(&home, &home.alpha, "scripts");
    assert_eq!(scripts["lint"]["cmd"], "cargo clippy --all-targets");
    assert_eq!(scripts["lint"]["description"], "静态检查");

    let missing_resource = run(
        &home.root,
        &[
            "resource",
            "edit",
            "site",
            "nope",
            "--project",
            &home.alpha,
            "--url",
            "https://x.example",
            "--json",
        ],
    );
    assert_eq!(missing_resource.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_resource)["error"]["code"], "not_found");
    let bad_kind = run(
        &home.root,
        &["resource", "list", "--project", &home.alpha, "--kind", "unknown", "--json"],
    );
    assert_eq!(bad_kind.status.code(), Some(2));
    assert_eq!(stdout_json(&bad_kind)["error"]["code"], "usage");

    // 删除
    let no_yes = run(
        &home.root,
        &[
            "resource",
            "remove",
            "site",
            "portal",
            "--project",
            &home.alpha,
            "--json",
        ],
    );
    assert_eq!(no_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&no_yes)["error"]["code"],
        "confirmation_required"
    );
    let remove_dry = assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "site",
                "portal",
                "--project",
                &home.alpha,
                "--dry-run",
                "--json",
            ],
        ),
        "resource remove dry-run",
    );
    assert_eq!(remove_dry["data"]["dry_run"], true);
    assert!(
        project_field(&home, &home.alpha, "sites")
            .get("portal")
            .is_some()
    );
    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "site",
                "portal",
                "--project",
                &home.alpha,
                "--yes",
                "--json",
            ],
        ),
        "resource remove site",
    );
    assert!(
        project_field(&home, &home.alpha, "sites")
            .get("portal")
            .is_none()
    );

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "open",
                "main",
                "--project",
                &home.alpha,
                "--yes",
                "--json",
            ],
        ),
        "resource remove open",
    );
    let opens = project_field(&home, &home.alpha, "opens");
    assert!(opens.get("main").is_none());
    assert!(
        project_field(&home, &home.alpha, "default_open")
            .as_str()
            .unwrap_or("")
            .is_empty()
    );

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "database",
                "local2",
                "--project",
                &home.alpha,
                "--yes",
                "--json",
            ],
        ),
        "resource remove database",
    );
    assert!(
        project_field(&home, &home.alpha, "databases")
            .get("local2")
            .is_none()
    );
    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "script",
                "deploy",
                "--project",
                &home.alpha,
                "--yes",
                "--json",
            ],
        ),
        "resource remove script",
    );
    assert!(
        project_field(&home, &home.alpha, "scripts")
            .get("deploy")
            .is_none()
    );
    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "tunnel",
                "db",
                "--project",
                &home.alpha,
                "--yes",
                "--json",
            ],
        ),
        "resource remove tunnel",
    );
    assert!(
        project_field(&home, &home.alpha, "tunnels")
            .get("db")
            .is_none()
    );

    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "remove",
                "connection",
                &conn2,
                "--yes",
                "--json",
            ],
        ),
        "resource remove connection",
    );
    let connections = read_yaml(&home.root.join("connections.yaml"));
    assert!(connections["connections"].get(conn2.as_str()).is_none());
    let refs = project_field(&home, &home.alpha, "connections");
    assert!(refs.as_array().map(|list| list.is_empty()).unwrap_or(true));

    let missing_remove = run(
        &home.root,
        &[
            "resource",
            "remove",
            "site",
            "nope",
            "--project",
            &home.alpha,
            "--yes",
            "--json",
        ],
    );
    assert_eq!(missing_remove.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_remove)["error"]["code"], "not_found");
}

#[test]
fn connection_secret_commands_roundtrip() {
    let mut home = TempHome::with_fixture("conn-secret");
    let conn = format!("{}_pw", home.alpha);
    home.track_connection_secret(&conn);
    assert_ok(
        &run(
            &home.root,
            &[
                "resource",
                "add",
                "connection",
                &conn,
                "--host",
                "10.1.1.1",
                "--json",
            ],
        ),
        "add connection for secret",
    );

    let dry = assert_ok(
        &run_stdin(
            &home.root,
            &[
                "secret",
                "set",
                "--connection",
                &conn,
                "--value-stdin",
                "--dry-run",
                "--json",
            ],
            "",
        ),
        "secret set connection dry-run",
    );
    assert_eq!(dry["data"]["scope"], "connection");
    assert_eq!(dry["data"]["connection"], conn.as_str());
    assert_eq!(dry["data"]["kind"], "connection");
    assert_eq!(dry["data"]["dry_run"], true);
    let not_found = run(&home.root, &["secret", "get", "--connection", &conn, "--json"]);
    assert_eq!(not_found.status.code(), Some(1));
    assert_eq!(stdout_json(&not_found)["error"]["code"], "not_found");

    let set_output = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            "--connection",
            &conn,
            "--value-stdin",
            "--json",
        ],
        "机密 pass\n",
    );
    assert!(!stdout_text(&set_output).contains("机密 pass"));
    let set = assert_ok(&set_output, "secret set connection");
    assert_eq!(set["data"]["scope"], "connection");
    assert_eq!(set["data"]["connection"], conn.as_str());
    assert_eq!(set["data"]["dry_run"], false);

    let got = assert_ok(
        &run(&home.root, &["secret", "get", "--connection", &conn, "--json"]),
        "secret get connection",
    );
    assert_eq!(got["data"]["scope"], "connection");
    assert_eq!(got["data"]["connection"], conn.as_str());
    assert_eq!(got["data"]["value"], "机密 pass");

    let no_yes = run(&home.root, &["secret", "remove", "--connection", &conn, "--json"]);
    assert_eq!(no_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&no_yes)["error"]["code"],
        "confirmation_required"
    );
    let remove_dry = assert_ok(
        &run(
            &home.root,
            &["secret", "remove", "--connection", &conn, "--dry-run", "--json"],
        ),
        "secret remove connection dry-run",
    );
    assert_eq!(remove_dry["data"]["scope"], "connection");
    assert_eq!(remove_dry["data"]["dry_run"], true);
    let still = assert_ok(
        &run(&home.root, &["secret", "get", "--connection", &conn, "--json"]),
        "secret still present",
    );
    assert_eq!(still["data"]["value"], "机密 pass");

    let removed = assert_ok(
        &run(
            &home.root,
            &["secret", "remove", "--connection", &conn, "--yes", "--json"],
        ),
        "secret remove connection",
    );
    assert_eq!(removed["data"]["scope"], "connection");
    assert_eq!(removed["data"]["dry_run"], false);
    let gone = run(&home.root, &["secret", "get", "--connection", &conn, "--json"]);
    assert_eq!(gone.status.code(), Some(1));
    assert_eq!(stdout_json(&gone)["error"]["code"], "not_found");

    let desc = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            "--connection",
            &conn,
            "--value-stdin",
            "--description",
            "x",
            "--json",
        ],
        "pw",
    );
    assert_eq!(desc.status.code(), Some(2));
    assert_eq!(stdout_json(&desc)["error"]["code"], "usage");
}
