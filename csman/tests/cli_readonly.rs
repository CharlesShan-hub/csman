//! `csman-cli` 只读命令集成测试：临时 `CSMAN_HOME`，不碰真实配置与凭据。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct TempHome(PathBuf);

impl TempHome {
    fn with_fixture(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("csman-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let demo = root.join("repo-demo");
        let archived = root.join("repo-archived");
        std::fs::create_dir_all(&demo).unwrap();
        std::fs::create_dir_all(&archived).unwrap();
        std::fs::write(
            demo.join("justfile"),
            "output := \"default-out\"\nexport env := 'dev'\n\nbuild:\n    echo {{output}}\n",
        )
        .unwrap();

        let demo_path = serde_json::to_string(&demo.display().to_string()).unwrap();
        let archived_path = serde_json::to_string(&archived.display().to_string()).unwrap();
        let projects = format!(
            "projects:
  - name: demo
    path: {demo_path}
    group: 后端
    description: 示例项目
    default_script: build
    default_open: root
    script_notes:
      build: 构建项目
    no_confirm_scripts:
      - deploy
    script_args:
      build:
        env: prod
    just_values:
      output: custom
    opens:
      root: {{}}
    sites:
      docs:
        url: https://example.com
        description: 文档
    tunnels:
      db: cfg/tunnel.yaml
    notes:
      部署: |
        第一步
        第二步
      排错: 看日志
    scripts:
      deploy: just deploy
  - name: archived
    path: {archived_path}
    group: 归档
"
        );
        std::fs::write(root.join("projects.yaml"), projects).unwrap();
        std::fs::write(root.join("config.yaml"), "hidden_projects:\n  - archived\n").unwrap();
        Self(root)
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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

fn find_named<'a>(items: &'a Value, key: &str, name: &str) -> &'a Value {
    items
        .as_array()
        .unwrap_or_else(|| panic!("不是数组：{items}"))
        .iter()
        .find(|item| item.get(key).and_then(Value::as_str) == Some(name))
        .unwrap_or_else(|| panic!("找不到 {key}={name}：{items}"))
}

#[test]
fn version_text_and_json() {
    let home = TempHome::with_fixture("version");

    let text = run(&home.0, &["version"]);
    assert!(text.status.success());
    assert_eq!(
        stdout_text(&text),
        format!("csman-cli {}\n", env!("CARGO_PKG_VERSION"))
    );

    let json = run(&home.0, &["--json", "version"]);
    assert!(json.status.success());
    let value = stdout_json(&json);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["name"], "csman-cli");
    assert_eq!(value["data"]["version"], env!("CARGO_PKG_VERSION"));

    let flag = run(&home.0, &["--version"]);
    assert!(flag.status.success());
    assert!(stdout_text(&flag).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn project_list_filters_and_flags() {
    let home = TempHome::with_fixture("list");

    let all = run(&home.0, &["--json", "project", "list"]);
    assert!(all.status.success());
    let value = stdout_json(&all);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["count"], 2);
    let projects = &value["data"]["projects"];
    let demo = find_named(projects, "name", "demo");
    assert_eq!(demo["group"], "后端");
    assert_eq!(demo["default_script"], "build");
    assert_eq!(demo["path_exists"], true);
    assert_eq!(demo["archived"], false);
    assert_eq!(demo["hidden"], false);
    let archived = find_named(projects, "name", "archived");
    assert_eq!(archived["archived"], true);
    assert_eq!(archived["hidden"], true);

    let group = run(&home.0, &["project", "list", "--json", "--group", "归档"]);
    assert!(group.status.success());
    let value = stdout_json(&group);
    assert_eq!(value["data"]["count"], 1);
    assert_eq!(value["data"]["projects"][0]["name"], "archived");

    let search = run(&home.0, &["--json", "project", "list", "--search", "示例"]);
    assert!(search.status.success());
    let value = stdout_json(&search);
    assert_eq!(value["data"]["count"], 1);
    assert_eq!(value["data"]["projects"][0]["name"], "demo");

    let text = run(&home.0, &["project", "list"]);
    assert!(text.status.success());
    let text = stdout_text(&text);
    assert!(text.contains("demo"));
    assert!(text.contains("[归档、隐藏]"));
}

#[test]
fn project_show_details() {
    let home = TempHome::with_fixture("show");

    let output = run(&home.0, &["project", "show", "demo", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = stdout_json(&output);
    assert_eq!(value["ok"], true);
    let data = &value["data"];
    assert_eq!(data["name"], "demo");
    assert_eq!(data["path_exists"], true);
    assert_eq!(data["default_script"], "build");

    let build = find_named(&data["scripts"], "name", "build");
    assert_eq!(build["cmd"], "just build");
    assert_eq!(build["description"], "构建项目");
    assert_eq!(build["confirm"], true);
    assert_eq!(build["saved_args"]["env"], "prod");
    let deploy = find_named(&data["scripts"], "name", "deploy");
    assert_eq!(deploy["confirm"], false);

    assert_eq!(data["opens"][0]["name"], "root");
    assert_eq!(data["opens"][0]["default"], true);
    assert_eq!(data["sites"][0]["url"], "https://example.com");
    assert_eq!(data["tunnels"][0]["config"], "cfg/tunnel.yaml");
    let notes = data["notes"].as_array().unwrap();
    assert!(notes.iter().any(|item| item == "部署"));
    assert!(notes.iter().any(|item| item == "排错"));

    let output_var = find_named(&data["just_vars"], "name", "output");
    assert_eq!(output_var["default"], "default-out");
    assert_eq!(output_var["overridden"], true);
    assert_eq!(output_var["value"], "custom");
    let env_var = find_named(&data["just_vars"], "name", "env");
    assert_eq!(env_var["default"], "dev");
    assert_eq!(env_var["overridden"], false);
    assert!(env_var["value"].is_null());

    let text = run(&home.0, &["project", "show", "demo"]);
    assert!(text.status.success());
    let text = stdout_text(&text);
    assert!(text.contains("项目：demo"));
    assert!(text.contains("已存参数：env=prod"));
    assert!(text.contains("docs  https://example.com"));
    assert!(text.contains("output = custom（覆盖）"));
    assert!(!text.to_lowercase().contains("password"));
}

#[test]
fn note_list_and_show() {
    let home = TempHome::with_fixture("note");

    let list = run(&home.0, &["note", "list", "demo", "--json"]);
    assert!(list.status.success());
    let value = stdout_json(&list);
    assert_eq!(value["data"]["count"], 2);
    let deploy = find_named(&value["data"]["notes"], "title", "部署");
    assert_eq!(deploy["summary"], "第一步");

    let show = run(&home.0, &["note", "show", "demo", "部署"]);
    assert!(show.status.success());
    assert_eq!(stdout_text(&show), "第一步\n第二步\n");

    let json = run(&home.0, &["--json", "note", "show", "demo", "排错"]);
    assert!(json.status.success());
    let value = stdout_json(&json);
    assert_eq!(value["data"]["project"], "demo");
    assert_eq!(value["data"]["title"], "排错");
    assert_eq!(value["data"]["content"], "看日志");

    let missing = run(&home.0, &["note", "show", "demo", "不存在", "--json"]);
    assert_eq!(missing.status.code(), Some(1));
    let value = stdout_json(&missing);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "not_found");
    assert!(String::from_utf8_lossy(&missing.stderr).contains("错误："));
}

#[test]
fn doctor_and_failures() {
    let home = TempHome::with_fixture("doctor");

    let all = run(&home.0, &["doctor", "--json"]);
    assert!(all.status.success());
    let value = stdout_json(&all);
    assert_eq!(value["data"]["projects"], 2);
    assert_eq!(value["data"]["errors"], 0);
    assert_eq!(value["data"]["warnings"], 1);
    assert_eq!(value["data"]["items"][0]["level"], "warn");
    assert_eq!(value["data"]["items"][0]["project"], "archived");

    let one = run(&home.0, &["doctor", "demo", "--json"]);
    assert!(one.status.success());
    let value = stdout_json(&one);
    assert_eq!(value["data"]["projects"], 1);
    assert_eq!(value["data"]["warnings"], 0);

    let missing = run(&home.0, &["project", "show", "missing", "--json"]);
    assert_eq!(missing.status.code(), Some(1));
    let value = stdout_json(&missing);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "not_found");

    let usage = run(&home.0, &["--json", "project"]);
    assert_eq!(usage.status.code(), Some(2));
    let value = stdout_json(&usage);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("csman-cli skill")
    );

    let wrong = run(&home.0, &["nope"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("csman-cli skill"));
}

#[test]
fn skill_outputs_and_installs_doc() {
    let home = TempHome::with_fixture("skill");

    let text = run(&home.0, &["skill"]);
    assert!(text.status.success());
    let text = stdout_text(&text);
    assert!(text.starts_with("---\nname: csman\n"), "{text}");
    assert!(text.contains("csman-cli project show"));
    assert!(text.contains("confirmation_required"));

    let json = run(&home.0, &["--json", "skill"]);
    assert!(json.status.success());
    let value = stdout_json(&json);
    assert_eq!(value["data"]["name"], "csman");
    assert_eq!(
        value["data"]["content"].as_str().unwrap().trim_end(),
        text.trim_end()
    );

    let skills = home.0.join("skills");
    let installed = run(
        &home.0,
        &["skill", "--dir", skills.to_str().unwrap(), "--json"],
    );
    assert!(
        installed.status.success(),
        "{}",
        String::from_utf8_lossy(&installed.stderr)
    );
    let file = skills.join("csman").join("SKILL.md");
    assert!(file.is_file(), "技能文档应写到 {}", file.display());
    let on_disk = std::fs::read_to_string(&file).unwrap();
    assert_eq!(on_disk.trim_end(), text.trim_end());
    let value = stdout_json(&installed);
    assert_eq!(value["data"]["installed"], true);
    assert!(
        value["data"]["path"]
            .as_str()
            .unwrap()
            .ends_with("SKILL.md")
    );
}
