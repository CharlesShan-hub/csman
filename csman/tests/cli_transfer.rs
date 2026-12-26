//! `csman-cli` 备份恢复与导入导出集成测试。
//!
//! 全部使用临时 `CSMAN_HOME`；会写入系统凭据存储的用例使用带进程号的唯一项目名 / 键名，
//! 并在结束时通过 CLI 清理，不留下真实凭据。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const BACKUP_PASSWORD: &str = "correct-horse-battery";

struct TempHome {
    root: PathBuf,
    alpha: String,
    beta: String,
    secret_cleanup: Vec<(String, String)>,
}

impl TempHome {
    fn with_fixture(name: &str) -> Self {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("csman-cli-transfer-{name}-{pid}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let alpha_path = root.join("repo-alpha");
        let beta_path = root.join("repo-beta");
        std::fs::create_dir_all(&alpha_path).unwrap();
        std::fs::create_dir_all(&beta_path).unwrap();

        let key = format!("{}_{}", name.replace('-', "_"), pid);
        let alpha = format!("cli_xfer_{key}_a");
        let beta = format!("cli_xfer_{key}_b");
        let quote = |text: &str| serde_json::to_string(text).unwrap();

        std::fs::write(
            root.join("connections.yaml"),
            "connections:\n  shared:\n    host: 10.0.0.5\n    port: \"2222\"\n    user: ops\n    url: \"\"\n",
        )
        .unwrap();
        let projects = format!(
            "projects:
  - name: {alpha}
    path: {}
    group: 后端
    description: 初始描述
    connections:
      - shared
    databases:
      appdb:
        kind: postgres
        host: localhost
        port: \"5432\"
        database: app
        username: postgres
        note: 主库
    sites:
      文档:
        url: https://docs.example.com
        description: 项目文档
    tunnels:
      内网:
        config: ~/.ssh/config
    secrets:
      api_key: 接口密钥
    opens:
      编辑器:
        editor: code
        dir: .
    notes:
      已有: 旧正文
  - name: {beta}
    path: {}
",
            quote(&alpha_path.display().to_string()),
            quote(&beta_path.display().to_string()),
        );
        std::fs::write(root.join("projects.yaml"), projects).unwrap();
        std::fs::write(root.join("config.yaml"), "groups:\n  - 后端\n").unwrap();

        Self {
            root,
            alpha,
            beta,
            secret_cleanup: Vec::new(),
        }
    }

    fn track_secret(&mut self, project: &str, key: &str) {
        self.secret_cleanup
            .push((project.to_string(), key.to_string()));
    }

    fn projects_path(&self) -> PathBuf {
        self.root.join("projects.yaml")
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
        let _ = std::fs::remove_dir_all(&self.root);
    }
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
    // 某些用法错误会在读 stdin 前退出，写管道失败不应让测试本身 panic。
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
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

fn read_yaml(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_yaml::from_str(&text).unwrap_or(Value::Null)
}

fn parse_yaml(text: &str) -> Value {
    serde_yaml::from_str(text).unwrap_or(Value::Null)
}

fn project_entry<'a>(projects: &'a Value, name: &str) -> Option<&'a Value> {
    projects
        .get("projects")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(name))
}

fn seed_secret(home: &mut TempHome, project: &str, key: &str, value: &str) {
    let out = run_stdin(
        &home.root,
        &["secret", "set", project, key, "--value-stdin", "--json"],
        value,
    );
    assert_ok(&out, &format!("seed secret {key}"));
    home.track_secret(project, key);
}

#[test]
fn backup_create_info_restore_roundtrip() {
    let mut home = TempHome::with_fixture("backup");
    let alpha = home.alpha.clone();
    seed_secret(&mut home, &alpha, "api_key", "backup-secret-value");
    // seed 之后读取：`secret set` 会按模型规范重写 projects.yaml
    let original_projects = std::fs::read_to_string(home.projects_path()).unwrap();

    let backup_path = home.root.join("snapshot.csmanbak");
    let backup_str = backup_path.to_str().unwrap();
    let created = run_stdin(
        &home.root,
        &[
            "backup",
            "create",
            "--output",
            backup_str,
            "--hint",
            "测试提示",
            "--password-stdin",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    let value = assert_ok(&created, "backup create");
    assert_eq!(value["data"]["path"], backup_str);
    let files: Vec<&str> = value["data"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(files.contains(&"projects.yaml"));
    assert!(files.contains(&"connections.yaml"));
    assert_eq!(value["data"]["project_passwords"], 1);
    assert_eq!(value["data"]["connection_passwords"], 0);
    let raw_backup = std::fs::read_to_string(&backup_path).unwrap();
    assert!(raw_backup.contains("csman-backup"));
    assert!(!raw_backup.contains("backup-secret-value"));

    // backup info 不需要密码
    let info = run(&home.root, &["backup", "info", backup_str, "--json"]);
    let value = assert_ok(&info, "backup info");
    assert_eq!(value["data"]["path"], backup_str);
    assert_eq!(value["data"]["hint"], "测试提示");
    assert!(!value["data"]["created_at"].as_str().unwrap().is_empty());
    assert!(!value["data"]["csman_version"].as_str().unwrap().is_empty());
    let info_text = run(&home.root, &["backup", "info", backup_str]);
    assert!(info_text.status.success());
    let text = stdout_text(&info_text);
    assert!(text.contains("创建时间："));
    assert!(text.contains("密码提示：测试提示"));

    // 改动当前配置与凭据，随后恢复应回到备份时状态
    let changed = original_projects.replace("初始描述", "已改动描述");
    assert_ne!(changed, original_projects);
    std::fs::write(home.projects_path(), &changed).unwrap();
    let updated = run_stdin(
        &home.root,
        &[
            "secret",
            "set",
            &home.alpha,
            "api_key",
            "--value-stdin",
            "--json",
        ],
        "new-secret-value",
    );
    assert_ok(&updated, "update secret");
    // `secret set` 会重写 projects.yaml，以实际落盘内容作为「当前状态」基线
    let after_update = std::fs::read_to_string(home.projects_path()).unwrap();
    assert!(after_update.contains("已改动描述"));

    // 缺 --password-stdin 是用法错误（退出码 2）
    let missing_stdin = run(
        &home.root,
        &["backup", "restore", backup_str, "--yes", "--json"],
    );
    assert_eq!(missing_stdin.status.code(), Some(2));
    assert_eq!(stdout_json(&missing_stdin)["error"]["code"], "usage");

    // 缺 --yes 是确认门槛（退出码 3），不执行覆盖
    let missing_yes = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            backup_str,
            "--password-stdin",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    assert_eq!(missing_yes.status.code(), Some(3));
    assert_eq!(
        stdout_json(&missing_yes)["error"]["code"],
        "confirmation_required"
    );
    assert_eq!(
        std::fs::read_to_string(home.projects_path()).unwrap(),
        after_update
    );

    // 错密码：invalid_password 且不覆盖
    let wrong = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            backup_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        "wrong-password-1",
    );
    assert_eq!(wrong.status.code(), Some(1));
    assert_eq!(stdout_json(&wrong)["error"]["code"], "invalid_password");
    assert!(stderr_text(&wrong).contains("备份密码错误"));
    assert_eq!(
        std::fs::read_to_string(home.projects_path()).unwrap(),
        after_update
    );

    let restored = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            backup_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    let value = assert_ok(&restored, "backup restore");
    let files: Vec<&str> = value["data"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(files.contains(&"projects.yaml"));
    assert_eq!(value["data"]["passwords"], 1);
    let backup_dir = value["data"]["backup_dir"].as_str().unwrap().to_string();
    assert!(!backup_dir.is_empty());
    let backup_dir = PathBuf::from(backup_dir);
    assert!(backup_dir.is_dir());
    assert!(
        std::fs::read_to_string(backup_dir.join("projects.yaml"))
            .unwrap()
            .contains("已改动描述")
    );
    assert_eq!(
        std::fs::read_to_string(home.projects_path()).unwrap(),
        original_projects
    );

    let secret = run(&home.root, &["secret", "get", &home.alpha, "api_key"]);
    assert!(secret.status.success());
    assert_eq!(stdout_text(&secret), "backup-secret-value\n");
}

#[test]
fn backup_create_default_output_uses_home_dir() {
    let home = TempHome::with_fixture("backup-default");
    let mut child = Command::new(env!("CARGO_BIN_EXE_csman-cli"))
        .args([
            "backup",
            "create",
            "--hint",
            "默认路径",
            "--password-stdin",
            "--json",
        ])
        .env("CSMAN_HOME", &home.root)
        .env("USERPROFILE", &home.root)
        .env("HOME", &home.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(BACKUP_PASSWORD.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let value = assert_ok(&output, "backup create default");
    let path = PathBuf::from(value["data"]["path"].as_str().unwrap());
    assert_eq!(path.parent(), Some(home.root.as_path()));
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("csman-backup-"), "name={name}");
    assert!(name.ends_with(".csmanbak"), "name={name}");
    assert!(path.is_file());
}

#[test]
fn backup_errors_are_specific() {
    let home = TempHome::with_fixture("backup-errors");
    let backup_path = home.root.join("valid.csmanbak");
    let backup_str = backup_path.to_str().unwrap();

    // 缺 --password-stdin：用法错误，不生成文件
    let missing_flag = run(
        &home.root,
        &["backup", "create", "--output", backup_str, "--json"],
    );
    assert_eq!(missing_flag.status.code(), Some(2));
    assert_eq!(stdout_json(&missing_flag)["error"]["code"], "usage");
    assert!(!backup_path.exists());

    // 密码少于 8 位：invalid_password，错误文案明确
    let short = run_stdin(
        &home.root,
        &[
            "backup",
            "create",
            "--output",
            backup_str,
            "--password-stdin",
            "--json",
        ],
        "short",
    );
    assert_eq!(short.status.code(), Some(1));
    assert_eq!(stdout_json(&short)["error"]["code"], "invalid_password");
    assert!(stderr_text(&short).contains("至少 8 位"));
    assert!(!backup_path.exists());

    // 空密码
    let empty = run_stdin(
        &home.root,
        &[
            "backup",
            "create",
            "--output",
            backup_str,
            "--password-stdin",
            "--json",
        ],
        "\n",
    );
    assert_eq!(empty.status.code(), Some(1));
    assert_eq!(stdout_json(&empty)["error"]["code"], "invalid_value");

    // 创建一份有效备份（无提示时显示「（无）」）
    let ok = run_stdin(
        &home.root,
        &[
            "backup",
            "create",
            "--output",
            backup_str,
            "--password-stdin",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    assert_ok(&ok, "valid backup");
    let info_text = run(&home.root, &["backup", "info", backup_str]);
    assert!(info_text.status.success());
    assert!(stdout_text(&info_text).contains("密码提示：（无）"));

    // 文件不存在
    let missing = home.root.join("missing.csmanbak");
    let missing_str = missing.to_str().unwrap();
    let info = run(&home.root, &["backup", "info", missing_str, "--json"]);
    assert_eq!(info.status.code(), Some(1));
    assert_eq!(stdout_json(&info)["error"]["code"], "not_found");
    assert!(stderr_text(&info).contains("备份文件不存在"));
    let restore = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            missing_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    assert_eq!(restore.status.code(), Some(1));
    assert_eq!(stdout_json(&restore)["error"]["code"], "not_found");

    // 不是 JSON / 不是 csman 备份文件
    let garbage = home.root.join("garbage.csmanbak");
    let garbage_str = garbage.to_str().unwrap();
    std::fs::write(&garbage, "not a backup").unwrap();
    let info = run(&home.root, &["backup", "info", garbage_str, "--json"]);
    assert_eq!(info.status.code(), Some(1));
    assert_eq!(stdout_json(&info)["error"]["code"], "invalid_backup");
    assert!(stderr_text(&info).contains("不是有效的 csman 备份文件"));
    let restore = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            garbage_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    assert_eq!(restore.status.code(), Some(1));
    assert_eq!(stdout_json(&restore)["error"]["code"], "invalid_backup");

    // 空 JSON 对象：不是 csman 备份文件
    let other = home.root.join("other.csmanbak");
    let other_str = other.to_str().unwrap();
    std::fs::write(&other, "{\"format\":\"other\"}").unwrap();
    let info = run(&home.root, &["backup", "info", other_str, "--json"]);
    assert_eq!(info.status.code(), Some(1));
    assert_eq!(stdout_json(&info)["error"]["code"], "invalid_backup");
    assert!(stderr_text(&info).contains("不是 csman 备份文件"));

    // 有效外壳但密文被改坏：解密失败按「密码错误或文件已损坏」处理
    let corrupted = home.root.join("corrupted.csmanbak");
    let corrupted_str = corrupted.to_str().unwrap();
    let mut wrapper: Value =
        serde_json::from_str(&std::fs::read_to_string(&backup_path).unwrap()).unwrap();
    wrapper["payload"] = Value::String("AAAA".into());
    std::fs::write(&corrupted, serde_json::to_string(&wrapper).unwrap()).unwrap();
    let restore = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            corrupted_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        BACKUP_PASSWORD,
    );
    assert_eq!(restore.status.code(), Some(1));
    assert_eq!(stdout_json(&restore)["error"]["code"], "invalid_password");
    assert!(stderr_text(&restore).contains("备份密码错误或文件已损坏"));

    // 错密码恢复
    let wrong = run_stdin(
        &home.root,
        &[
            "backup",
            "restore",
            backup_str,
            "--password-stdin",
            "--yes",
            "--json",
        ],
        "another-wrong-password",
    );
    assert_eq!(wrong.status.code(), Some(1));
    assert_eq!(stdout_json(&wrong)["error"]["code"], "invalid_password");
    assert!(stderr_text(&wrong).contains("备份密码错误或文件已损坏"));
}

#[test]
fn export_respects_password_flag_and_import_roundtrip() {
    let mut home = TempHome::with_fixture("transfer");
    let alpha = home.alpha.clone();
    let beta = home.beta.clone();
    seed_secret(&mut home, &alpha, "api_key", "alpha-api-secret");
    seed_secret(&mut home, &alpha, "db:appdb", "db-secret-123");

    // ---------- export ----------

    // 文本模式直接输出 YAML 原文（可解析、无额外提示）
    let site_out = run(&home.root, &["export", &alpha, "site", "文档"]);
    assert!(
        site_out.status.success(),
        "export site 失败：{}",
        stderr_text(&site_out)
    );
    let site_yaml = stdout_text(&site_out);
    let parsed = parse_yaml(&site_yaml);
    assert_eq!(parsed["type"], "site");
    assert_eq!(parsed["name"], "文档");
    assert_eq!(parsed["url"], "https://docs.example.com");
    assert_eq!(parsed["description"], "项目文档");

    // 密钥：默认不读密钥库、不带 value
    let secret_default = run(
        &home.root,
        &["export", &alpha, "secret", "api_key", "--json"],
    );
    let value = assert_ok(&secret_default, "export secret default");
    assert_eq!(value["data"]["project"], alpha.as_str());
    assert_eq!(value["data"]["type"], "secret");
    assert_eq!(value["data"]["name"], "api_key");
    assert_eq!(value["data"]["with_password"], false);
    let secret_yaml_default = value["data"]["yaml"].as_str().unwrap().to_string();
    assert!(!secret_yaml_default.contains("alpha-api-secret"));
    let parsed = parse_yaml(&secret_yaml_default);
    assert_eq!(parsed["type"], "secret");
    assert_eq!(parsed["key"], "api_key");
    assert_eq!(parsed["description"], "接口密钥");
    assert!(parsed.get("value").is_none());

    // 密钥：--with-password 才含值
    let secret_with = run(
        &home.root,
        &[
            "export",
            &alpha,
            "secret",
            "api_key",
            "--with-password",
            "--json",
        ],
    );
    let value = assert_ok(&secret_with, "export secret with password");
    assert_eq!(value["data"]["with_password"], true);
    let secret_yaml_with_pw = value["data"]["yaml"].as_str().unwrap().to_string();
    assert_eq!(
        parse_yaml(&secret_yaml_with_pw)["value"],
        "alpha-api-secret"
    );
    let secret_text = run(
        &home.root,
        &["export", &alpha, "secret", "api_key", "--with-password"],
    );
    assert!(secret_text.status.success());
    assert!(stdout_text(&secret_text).contains("value: alpha-api-secret"));

    // 数据库：类型别名 db；密码同样受 --with-password 控制
    let db_default = run(&home.root, &["export", &alpha, "db", "appdb", "--json"]);
    let value = assert_ok(&db_default, "export db default");
    assert_eq!(value["data"]["type"], "database");
    assert_eq!(value["data"]["name"], "appdb");
    let db_yaml_default = value["data"]["yaml"].as_str().unwrap().to_string();
    assert!(!db_yaml_default.contains("db-secret-123"));
    assert!(parse_yaml(&db_yaml_default).get("password").is_none());
    let db_with = run(
        &home.root,
        &[
            "export",
            &alpha,
            "database",
            "appdb",
            "--with-password",
            "--json",
        ],
    );
    let value = assert_ok(&db_with, "export db with password");
    let db_yaml_with_pw = value["data"]["yaml"].as_str().unwrap().to_string();
    let parsed = parse_yaml(&db_yaml_with_pw);
    assert_eq!(parsed["password"], "db-secret-123");
    assert_eq!(parsed["kind"], "postgres");
    assert_eq!(parsed["port"], "5432");

    // 全局连接 / 隧道 / 打开方式
    let conn_out = run(
        &home.root,
        &[
            "export",
            &alpha,
            "connection",
            "shared",
            "--with-password",
            "--json",
        ],
    );
    let value = assert_ok(&conn_out, "export connection");
    assert_eq!(value["data"]["type"], "connection");
    assert_eq!(value["data"]["name"], "shared");
    let conn_yaml = value["data"]["yaml"].as_str().unwrap().to_string();
    let parsed = parse_yaml(&conn_yaml);
    assert_eq!(parsed["type"], "ssh-connection");
    assert_eq!(parsed["host"], "10.0.0.5");
    assert_eq!(parsed["port"], "2222");
    assert_eq!(parsed["user"], "ops");
    assert!(parsed.get("password").is_none());

    let tunnel = run(&home.root, &["export", &alpha, "tunnel", "内网", "--json"]);
    let value = assert_ok(&tunnel, "export tunnel");
    assert_eq!(
        parse_yaml(value["data"]["yaml"].as_str().unwrap())["config"],
        "~/.ssh/config"
    );
    let open = run(&home.root, &["export", &alpha, "open", "编辑器", "--json"]);
    let value = assert_ok(&open, "export open");
    assert_eq!(
        parse_yaml(value["data"]["yaml"].as_str().unwrap())["editor"],
        "code"
    );

    // export 报错：非法类型 / 资源不存在 / 项目不存在
    let bad_kind = run(&home.root, &["export", &alpha, "widget", "x", "--json"]);
    assert_eq!(bad_kind.status.code(), Some(2));
    assert_eq!(stdout_json(&bad_kind)["error"]["code"], "usage");
    let missing_site = run(&home.root, &["export", &alpha, "site", "不存在", "--json"]);
    assert_eq!(missing_site.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_site)["error"]["code"], "not_found");
    assert!(stderr_text(&missing_site).contains("可用：文档"));
    let missing_conn = run(
        &home.root,
        &["export", &alpha, "connection", "nope", "--json"],
    );
    assert_eq!(missing_conn.status.code(), Some(1));
    assert!(stderr_text(&missing_conn).contains("可用连接：shared"));
    let missing_project = run(
        &home.root,
        &["export", "no-such-project", "site", "文档", "--json"],
    );
    assert_eq!(missing_project.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_project)["error"]["code"], "not_found");

    // ---------- import ----------

    let projects_path = home.projects_path();
    let site_file = home.root.join("site.yaml");
    std::fs::write(&site_file, &site_yaml).unwrap();
    let site_file_str = site_file.to_str().unwrap();
    let before = std::fs::read_to_string(&projects_path).unwrap();

    // 不带 --yes：只输出计划预览，不写盘
    let preview = run(
        &home.root,
        &["import", &beta, "--file", site_file_str, "--json"],
    );
    let value = assert_ok(&preview, "import site preview");
    assert_eq!(value["data"]["project"], beta.as_str());
    assert_eq!(value["data"]["applied"], false);
    assert_eq!(value["data"]["needs_confirmation"], true);
    let plan = &value["data"]["plan"];
    assert_eq!(plan["type"], "site");
    assert_eq!(plan["name"], "文档");
    assert_eq!(plan["scope"], "project");
    assert_eq!(plan["project"], beta.as_str());
    assert_eq!(plan["section"], "sites");
    assert_eq!(plan["key"], "文档");
    assert_eq!(plan["overwrite"], false);
    assert_eq!(plan["writes_password"], false);
    assert_eq!(plan["attach_to"], Value::Null);
    assert_eq!(std::fs::read_to_string(&projects_path).unwrap(), before);

    let preview_text = run(&home.root, &["import", &beta, "--file", site_file_str]);
    assert!(preview_text.status.success());
    let text = stdout_text(&preview_text);
    assert!(text.contains("导入计划：站点 · 文档"), "text={text}");
    assert!(text.contains("sites / 文档"), "text={text}");
    assert!(text.contains("新增条目"), "text={text}");
    assert!(text.contains("未写入（仅为计划预览）"), "text={text}");

    // 带 --yes：预览后落盘
    let applied = run(
        &home.root,
        &["import", &beta, "--file", site_file_str, "--yes", "--json"],
    );
    let value = assert_ok(&applied, "import site");
    assert_eq!(value["data"]["applied"], true);
    assert_eq!(value["data"]["needs_confirmation"], false);
    let projects = read_yaml(&projects_path);
    let beta_entry = project_entry(&projects, &beta).unwrap();
    assert_eq!(
        beta_entry["sites"]["文档"]["url"],
        "https://docs.example.com"
    );
    assert_eq!(beta_entry["sites"]["文档"]["description"], "项目文档");

    let applied_text = run(
        &home.root,
        &["import", &beta, "--file", site_file_str, "--yes"],
    );
    assert!(applied_text.status.success());
    assert!(stdout_text(&applied_text).contains("已导入：文档"));

    // 再次预览：显示将覆盖已有条目
    let again = run(
        &home.root,
        &["import", &beta, "--file", site_file_str, "--json"],
    );
    let value = assert_ok(&again, "import site preview overwrite");
    assert_eq!(value["data"]["plan"]["overwrite"], true);

    // 导入密钥（stdin）：预览不泄露值；--yes 后凭据可读回
    let secret_preview = run_stdin(
        &home.root,
        &["import", &beta, "--file", "-", "--json"],
        &secret_yaml_with_pw,
    );
    let value = assert_ok(&secret_preview, "import secret preview");
    assert_eq!(value["data"]["applied"], false);
    let plan = &value["data"]["plan"];
    assert_eq!(plan["type"], "secret");
    assert_eq!(plan["name"], "api_key");
    assert_eq!(plan["scope"], "project");
    assert_eq!(plan["project"], beta.as_str());
    assert_eq!(plan["section"], "secrets");
    assert_eq!(plan["key"], "api_key");
    assert_eq!(plan["overwrite"], false);
    assert_eq!(plan["writes_password"], true);
    assert!(!stdout_text(&secret_preview).contains("alpha-api-secret"));
    assert!(!stderr_text(&secret_preview).contains("alpha-api-secret"));
    let projects = read_yaml(&projects_path);
    assert!(
        project_entry(&projects, &beta)
            .unwrap()
            .get("secrets")
            .is_none()
    );

    let secret_applied = run_stdin(
        &home.root,
        &["import", &beta, "--file", "-", "--yes", "--json"],
        &secret_yaml_with_pw,
    );
    let value = assert_ok(&secret_applied, "import secret");
    assert_eq!(value["data"]["applied"], true);
    assert!(!stdout_text(&secret_applied).contains("alpha-api-secret"));
    home.track_secret(&beta, "api_key");
    let projects = read_yaml(&projects_path);
    assert_eq!(
        project_entry(&projects, &beta).unwrap()["secrets"]["api_key"],
        "接口密钥"
    );
    let got = run(&home.root, &["secret", "get", &beta, "api_key"]);
    assert!(got.status.success());
    assert_eq!(stdout_text(&got), "alpha-api-secret\n");

    // 导入数据库（文件 + 含密码）：预览不泄露密码，落盘后凭据可读回
    let db_file = home.root.join("appdb.yaml");
    std::fs::write(&db_file, &db_yaml_with_pw).unwrap();
    let db_file_str = db_file.to_str().unwrap();
    let db_preview = run(
        &home.root,
        &["import", &beta, "--file", db_file_str, "--json"],
    );
    let value = assert_ok(&db_preview, "import db preview");
    let plan = &value["data"]["plan"];
    assert_eq!(plan["type"], "database");
    assert_eq!(plan["name"], "appdb");
    assert_eq!(plan["section"], "databases");
    assert_eq!(plan["key"], "appdb");
    assert_eq!(plan["writes_password"], true);
    assert_eq!(plan["overwrite"], false);
    assert!(!stdout_text(&db_preview).contains("db-secret-123"));
    assert!(!stdout_text(&db_preview).contains("alpha-api-secret"));

    let db_applied = run(
        &home.root,
        &["import", &beta, "--file", db_file_str, "--yes", "--json"],
    );
    assert_ok(&db_applied, "import db");
    home.track_secret(&beta, "db:appdb");
    let projects = read_yaml(&projects_path);
    let beta_entry = project_entry(&projects, &beta).unwrap();
    assert_eq!(beta_entry["databases"]["appdb"]["kind"], "postgres");
    assert_eq!(beta_entry["databases"]["appdb"]["host"], "localhost");
    assert_eq!(beta_entry["databases"]["appdb"]["note"], "主库");
    let got_db = run(&home.root, &["secret", "get", &beta, "db:appdb"]);
    assert!(got_db.status.success());
    assert_eq!(stdout_text(&got_db), "db-secret-123\n");

    // 导入全局连接（stdin，导出再导回）：关联到目标项目且不重复引用
    let conn_preview = run_stdin(
        &home.root,
        &["import", &alpha, "--file", "-", "--json"],
        &conn_yaml,
    );
    let value = assert_ok(&conn_preview, "import connection preview");
    let plan = &value["data"]["plan"];
    assert_eq!(plan["type"], "connection");
    assert_eq!(plan["name"], "shared");
    assert_eq!(plan["scope"], "global");
    assert_eq!(plan["project"], Value::Null);
    assert_eq!(plan["section"], "connections");
    assert_eq!(plan["key"], "shared");
    assert_eq!(plan["overwrite"], true);
    assert_eq!(plan["writes_password"], false);
    assert_eq!(plan["attach_to"], alpha.as_str());

    let conn_applied = run_stdin(
        &home.root,
        &["import", &alpha, "--file", "-", "--yes", "--json"],
        &conn_yaml,
    );
    let value = assert_ok(&conn_applied, "import connection");
    assert_eq!(value["data"]["applied"], true);
    let connections = read_yaml(&home.root.join("connections.yaml"));
    assert_eq!(connections["connections"]["shared"]["host"], "10.0.0.5");
    let projects = read_yaml(&projects_path);
    let refs: Vec<&str> = project_entry(&projects, &alpha).unwrap()["connections"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(refs, vec!["shared"]);

    // import 报错：类型非法 / YAML 损坏 / 文件缺失 / 项目不存在
    let unknown_type = run_stdin(
        &home.root,
        &["import", &beta, "--file", "-", "--json"],
        "type: widget\nname: x\n",
    );
    assert_eq!(unknown_type.status.code(), Some(1));
    assert_eq!(
        stdout_json(&unknown_type)["error"]["code"],
        "invalid_import"
    );
    assert!(stderr_text(&unknown_type).contains("无法识别 type"));

    let malformed = run_stdin(
        &home.root,
        &["import", &beta, "--file", "-", "--json"],
        "type: [\n",
    );
    assert_eq!(malformed.status.code(), Some(1));
    assert_eq!(stdout_json(&malformed)["error"]["code"], "invalid_import");
    assert!(stderr_text(&malformed).contains("YAML 解析失败"));

    let missing_file = run(
        &home.root,
        &["import", &beta, "--file", "no-such-import.yaml", "--json"],
    );
    assert_eq!(missing_file.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_file)["error"]["code"], "io_error");
    assert!(stderr_text(&missing_file).contains("读取文件失败"));

    let missing_project = run(
        &home.root,
        &["import", "no-such-project", "--file", "-", "--json"],
    );
    assert_eq!(missing_project.status.code(), Some(1));
    assert_eq!(stdout_json(&missing_project)["error"]["code"], "not_found");

    // JSON 输出不会出现明文凭据值（预览与结果）
    let serialized = json!({
        "site": stdout_text(&site_out),
        "secret_preview": stdout_text(&secret_preview),
        "db_preview": stdout_text(&db_preview),
    })
    .to_string();
    assert!(!serialized.contains("alpha-api-secret"));
    assert!(!serialized.contains("db-secret-123"));
}
