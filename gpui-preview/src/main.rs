//! csman 的 GPUI 只读原型。
//!
//! 目标不是复刻全部功能，而是验证三件事：
//! 1. 直接读 ~/.csman 的 YAML，中文正常显示；
//! 2. 侧栏选择项目、右侧详情切换，交互跟手；
//! 3. 结构足够清晰，后续可以往里面加脚本运行 / 复制密码 / 打开链接。
//!
//! 运行：`cargo run`（首次会编译 GPUI，需要几分钟）
//! 测试其它数据目录：`$env:CSMAN_HOME="C:\tmp\csman-demo"; cargo run`

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

use gpui::{
    App, Application, Bounds, Context, Div, FontWeight, SharedString, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};
use serde::Deserialize;

// 黛绿主题（与 Python 版 themes.py 的「黛绿」色板保持一致）
const BG: u32 = 0x011314;
const SIDEBAR: u32 = 0x06191a;
const CARD: u32 = 0x12282a;
const CARD_HOVER: u32 = 0x1a3436;
const TEXT: u32 = 0xe9f4ec;
const MUTED: u32 = 0x8fa79c;
const ACCENT: u32 = 0xb5ff58;
const SELECTED: u32 = 0x1e3a2e;
const DANGER: u32 = 0xff6b6b;
const DANGER_SOFT: u32 = 0x3a1f22;

const SIDEBAR_WIDTH: f32 = 300.0;

const AVATAR_COLORS: [u32; 6] = [
    0x5b8def, 0x8b7bf0, 0x4fae9e, 0xe0915a, 0xc9739b, 0x67a06b,
];

// ---------- YAML 数据 ----------

#[derive(Debug, Default, Deserialize)]
struct ProjectsFile {
    #[serde(default)]
    projects: Vec<Project>,
}

#[derive(Debug, Default, Deserialize)]
struct ConnectionsFile {
    #[serde(default)]
    connections: BTreeMap<String, Connection>,
}

#[derive(Debug, Default, Deserialize)]
struct Connection {
    #[serde(default)]
    host: String,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    user: String,
    #[serde(default)]
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Project {
    name: String,
    path: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    connections: Vec<String>,
    #[serde(default)]
    scripts: BTreeMap<String, ScriptValue>,
    #[serde(default)]
    sites: BTreeMap<String, SiteValue>,
    #[serde(default)]
    tunnels: BTreeMap<String, TunnelValue>,
    #[serde(default)]
    databases: BTreeMap<String, DatabaseEntry>,
    #[serde(default)]
    secrets: BTreeMap<String, Option<String>>,
    #[serde(default)]
    opens: BTreeMap<String, OpenValue>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum ScriptValue {
    Full {
        cmd: String,
        #[serde(default)]
        description: String,
    },
    Cmd(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum SiteValue {
    Full {
        url: String,
        #[serde(default)]
        description: String,
    },
    Url(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum TunnelValue {
    Full { config: String },
    Config(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum OpenValue {
    Full {
        #[serde(default)]
        editor: String,
        #[serde(default)]
        dir: String,
    },
    Dir(String),
}

#[derive(Debug, Clone, Default, Deserialize)]
struct DatabaseEntry {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    host: String,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    database: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    note: String,
}

impl DatabaseEntry {
    fn address(&self) -> String {
        let mut text = self.host.clone();
        if let Some(port) = self.port {
            text = format!("{text}:{port}");
        }
        if !self.database.is_empty() {
            text = format!("{text}/{}", self.database);
        }
        text
    }
}

impl ScriptValue {
    fn command(&self) -> &str {
        match self {
            ScriptValue::Full { cmd, .. } => cmd,
            ScriptValue::Cmd(cmd) => cmd,
        }
    }

    fn description(&self) -> &str {
        match self {
            ScriptValue::Full { description, .. } => description,
            ScriptValue::Cmd(_) => "",
        }
    }
}

impl SiteValue {
    fn url(&self) -> &str {
        match self {
            SiteValue::Full { url, .. } => url,
            SiteValue::Url(url) => url,
        }
    }

    fn description(&self) -> &str {
        match self {
            SiteValue::Full { description, .. } => description,
            SiteValue::Url(_) => "",
        }
    }
}

impl TunnelValue {
    fn config(&self) -> &str {
        match self {
            TunnelValue::Full { config } | TunnelValue::Config(config) => config,
        }
    }
}

impl OpenValue {
    fn parts(&self) -> (&str, &str) {
        match self {
            OpenValue::Full { editor, dir } => (dir, editor),
            OpenValue::Dir(dir) => (dir, ""),
        }
    }
}

impl Connection {
    fn address(&self) -> String {
        if !self.url.is_empty() {
            return self.url.clone();
        }
        let host = if let Some(port) = self.port {
            format!("{}:{port}", self.host)
        } else {
            self.host.clone()
        };
        if self.user.is_empty() {
            host
        } else {
            format!("{}@{host}", self.user)
        }
    }
}

fn config_dir() -> PathBuf {
    if let Ok(custom) = env::var("CSMAN_HOME") {
        return PathBuf::from(custom);
    }
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .unwrap_or_default();
    Path::new(&home).join(".csman")
}

fn read_yaml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("读取失败：{e}"))?;
    serde_yaml::from_str(&text).map_err(|e| format!("解析失败：{e}"))
}

fn parse_color(value: &str) -> Option<u32> {
    let text = value.trim().trim_start_matches('#');
    if text.len() != 6 {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// 浅色底配深字，深色底配白字（与 Python 版 _readable_on 一致）。
fn readable_on(color: u32) -> u32 {
    let r = ((color >> 16) & 0xff) as f32;
    let g = ((color >> 8) & 0xff) as f32;
    let b = (color & 0xff) as f32;
    if 0.299 * r + 0.587 * g + 0.114 * b > 165.0 {
        0x2b2b2b
    } else {
        0xffffff
    }
}

fn avatar_color(name: &str, custom: &str) -> u32 {
    parse_color(custom).unwrap_or_else(|| {
        let index = name.chars().map(|c| c as u32).sum::<u32>() as usize % AVATAR_COLORS.len();
        AVATAR_COLORS[index]
    })
}

// ---------- 状态 ----------

struct CsmanApp {
    projects: Vec<Project>,
    connections: BTreeMap<String, Connection>,
    selected: Option<usize>,
    source: PathBuf,
    error: Option<String>,
}

impl CsmanApp {
    fn load() -> Self {
        let dir = config_dir();
        let source = dir.join("projects.yaml");
        let connections_path = dir.join("connections.yaml");

        let projects = match read_yaml::<ProjectsFile>(&source) {
            Ok(file) => file.projects,
            Err(error) => {
                return Self {
                    projects: Vec::new(),
                    connections: BTreeMap::new(),
                    selected: None,
                    source,
                    error: Some(error),
                };
            }
        };

        let connections = read_yaml::<ConnectionsFile>(&connections_path)
            .map(|file| file.connections)
            .unwrap_or_default();

        let selected = if projects.is_empty() { None } else { Some(0) };

        Self {
            projects,
            connections,
            selected,
            source,
            error: None,
        }
    }

    fn group_count(&self) -> usize {
        let mut groups = std::collections::BTreeSet::new();
        for project in &self.projects {
            if !project.group.is_empty() {
                groups.insert(project.group.as_str());
            }
        }
        groups.len()
    }
}

// ---------- 通用小组件 ----------

fn muted(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(MUTED))
        .child(text.into())
}

fn pill(text: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(rgb(bg))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(fg))
        .child(text.into())
}

fn avatar(project: &Project) -> Div {
    let initial = project
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let background = avatar_color(&project.name, &project.color);
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(22.))
        .rounded(px(7.))
        .bg(rgb(background))
        .text_color(rgb(readable_on(background)))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .child(initial)
}

fn section(title: &str, count: usize, rows: Vec<(String, String)>) -> Div {
    let mut card = div()
        .flex()
        .flex_col()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(14.))
        .rounded(px(12.))
        .bg(rgb(CARD))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .mb(px(8.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(TEXT))
                        .child(title.to_string()),
                )
                .child(muted(format!("{count}"), 11.)),
        );

    for (name, info) in rows {
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(3.))
            .child(
                div()
                    .w(px(140.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_size(px(13.))
                    .text_color(rgb(TEXT))
                    .child(name),
            );
        if !info.is_empty() {
            row = row.child(
                div()
                    .flex_1()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(info),
            );
        }
        card = card.child(row);
    }

    card
}

// ---------- 视图 ----------

impl Render for CsmanApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("project-list")
            .flex_1()
            .overflow_y_scroll()
            .px(px(6.))
            .pb(px(6.));

        // 同名分组归到一起，保持首次出现的顺序（与 Python 版一致）
        let mut groups: Vec<(&str, Vec<(usize, &Project)>)> = Vec::new();
        for (index, project) in self.projects.iter().enumerate() {
            let group = project.group.as_str();
            if let Some((_, items)) = groups.iter_mut().find(|(name, _)| *name == group) {
                items.push((index, project));
            } else {
                groups.push((group, vec![(index, project)]));
            }
        }

        for (group, items) in groups {
            let title = if group.is_empty() { "未分组" } else { group };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MUTED))
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(8.))
                            .bg(rgb(CARD))
                            .text_size(px(10.))
                            .text_color(rgb(MUTED))
                            .child(format!("{}", items.len())),
                    ),
            );

            for (index, project) in items {
                let selected = self.selected == Some(index);
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(38.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(selected, |row| row.bg(rgb(SELECTED)))
                    .hover(|row| row.bg(rgb(CARD_HOVER)))
                    .id(("project", index))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(index);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(18.))
                            .rounded(px(2.))
                            .bg(rgb(if selected { ACCENT } else { SIDEBAR })),
                    )
                    .child(avatar(project))
                    .child(
                        div()
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_size(px(13.))
                            .text_color(rgb(if selected { TEXT } else { MUTED }))
                            .child(project.name.clone()),
                    );
                list = list.child(row);
            }
        }

        if self.projects.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .pt(px(36.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MUTED))
                            .child(if self.error.is_some() {
                                "项目数据读取失败"
                            } else {
                                "还没有项目"
                            }),
                    )
                    .child(muted(
                        if self.error.is_some() {
                            "检查 projects.yaml 是否存在"
                        } else {
                            "用 csman project-add 添加一个项目"
                        },
                        11.,
                    )),
            );
        }

        let sidebar = div()
            .flex()
            .flex_col()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .bg(rgb(SIDEBAR))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(14.))
                    .pt(px(14.))
                    .pb(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT))
                                    .child("csman"),
                            )
                            .child(muted(format!("v{}", env!("CARGO_PKG_VERSION")), 11.)),
                    )
                    .child(pill("只读", MUTED, CARD)),
            )
            .child(
                div()
                    .px(px(14.))
                    .pb(px(12.))
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child("项目环境管理器"),
            )
            .child(list);

        let mut content = div().flex().flex_col().gap(px(10.)).w_full();

        if let Some(error) = &self.error {
            content = content.child(
                div()
                    .p(px(16.))
                    .rounded(px(12.))
                    .bg(rgb(DANGER_SOFT))
                    .text_size(px(12.))
                    .text_color(rgb(DANGER))
                    .child(format!("读取 {} 失败：{error}", self.source.display())),
            );
        }

        if let Some(index) = self.selected {
            let project = &self.projects[index];

            let mut header = div()
                .flex()
                .flex_col()
                .px(px(18.))
                .py(px(16.))
                .rounded(px(12.))
                .bg(rgb(CARD))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT))
                                .child(project.name.clone()),
                        )
                        .when(!project.group.is_empty(), |row| {
                            row.child(pill(project.group.clone(), ACCENT, SELECTED))
                        }),
                );

            let mut meta = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .mt(px(8.));
            if !project.description.is_empty() {
                meta = meta.child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(project.description.clone()),
                );
            }
            meta = meta.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .size(px(5.))
                            .rounded(px(2.5))
                            .bg(rgb(MUTED)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child(project.path.clone()),
                    ),
            );
            header = header.child(meta);

            content = content.child(header);

            let mut sections: Vec<Div> = Vec::new();

            if !project.scripts.is_empty() {
                let rows = project
                    .scripts
                    .iter()
                    .map(|(name, script)| {
                        let command = script.command();
                        let description = script.description();
                        let info = if description.is_empty() {
                            command.to_string()
                        } else {
                            format!("{command}  ·  {description}")
                        };
                        (name.clone(), info)
                    })
                    .collect();
                sections.push(section("脚本", project.scripts.len(), rows));
            }

            if !project.connections.is_empty() {
                let rows = project
                    .connections
                    .iter()
                    .map(|name| {
                        let info = self
                            .connections
                            .iter()
                            .find(|(key, _)| key.eq_ignore_ascii_case(name))
                            .map(|(_, connection)| connection.address())
                            .unwrap_or_else(|| "未找到全局连接".to_string());
                        (name.clone(), info)
                    })
                    .collect();
                sections.push(section("连接", project.connections.len(), rows));
            }

            if !project.databases.is_empty() {
                let rows = project
                    .databases
                    .iter()
                    .map(|(name, database)| {
                        let mut info = database.address();
                        if !database.kind.is_empty() {
                            info = format!("{}  ·  {info}", database.kind);
                        }
                        if !database.username.is_empty() {
                            info = format!("{info}  ·  {}", database.username);
                        }
                        if !database.note.is_empty() {
                            info = format!("{info}  ·  {}", database.note);
                        }
                        (name.clone(), info)
                    })
                    .collect();
                sections.push(section("数据库", project.databases.len(), rows));
            }

            if !project.tunnels.is_empty() {
                let rows = project
                    .tunnels
                    .iter()
                    .map(|(name, tunnel)| (name.clone(), tunnel.config().to_string()))
                    .collect();
                sections.push(section("隧道", project.tunnels.len(), rows));
            }

            if !project.sites.is_empty() {
                let rows = project
                    .sites
                    .iter()
                    .map(|(name, site)| {
                        let description = site.description();
                        let info = if description.is_empty() {
                            site.url().to_string()
                        } else {
                            format!("{}  ·  {description}", site.url())
                        };
                        (name.clone(), info)
                    })
                    .collect();
                sections.push(section("链接", project.sites.len(), rows));
            }

            if !project.secrets.is_empty() {
                let rows = project
                    .secrets
                    .iter()
                    .map(|(name, description)| {
                        (
                            name.clone(),
                            description.clone().unwrap_or_else(|| "已设置".to_string()),
                        )
                    })
                    .collect();
                sections.push(section("密钥", project.secrets.len(), rows));
            }

            if !project.opens.is_empty() {
                let rows = project
                    .opens
                    .iter()
                    .map(|(name, open)| {
                        let (dir, editor) = open.parts();
                        let info = if editor.is_empty() {
                            dir.to_string()
                        } else {
                            format!("{}  ·  {editor}", if dir.is_empty() { "(项目根)" } else { dir })
                        };
                        (name.clone(), info)
                    })
                    .collect();
                sections.push(section("打开方式", project.opens.len(), rows));
            }

            if sections.is_empty() {
                content = content.child(
                    div()
                        .p(px(16.))
                        .rounded(px(12.))
                        .bg(rgb(CARD))
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("这个项目还没有登记任何资源"),
                );
            } else {
                for card in sections {
                    content = content.child(card);
                }
            }
        } else {
            content = content
                .flex()
                .h_full()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(SELECTED))
                                .child("csman"),
                        )
                        .child(muted("从左侧选择一个项目", 13.)),
                );
        }

        let detail = div()
            .flex_1()
            .h_full()
            .bg(rgb(BG))
            .child(
                div()
                    .id("detail-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .pl(px(8.))
                    .pr(px(16.))
                    .py(px(12.))
                    .child(content),
            );

        let status = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .pl(px(14.))
            .pr(px(14.))
            .bg(rgb(SIDEBAR))
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().size(px(8.)).rounded(px(4.)).bg(rgb(MUTED)))
                    .child(format!(
                        "就绪 · {} 个项目 · {} 个分组",
                        self.projects.len(),
                        self.group_count()
                    )),
            )
            .child("只读原型 · 点击左侧项目切换");

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Microsoft YaHei UI")
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(sidebar)
                    .child(detail),
            )
            .child(status)
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1060.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("csman");
                cx.new(|_| CsmanApp::load())
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
