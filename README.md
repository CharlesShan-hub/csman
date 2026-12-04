# csman - 项目资源管理器

早上开工，先翻三个终端找项目目录；想连服务器，再去聊天记录里搜 IP；数据库密码躺在某个「最终版2」的表格里；内网后台的地址，只记得「谁好像发过」。

csman 把这些散落在项目周边的东西收进同一张卡片：点开项目，脚本、SSH、数据库、链接、隧道、打开方式都在眼前。它不接管你的工作流，只负责让你少翻几次聊天记录。

仓库地址：https://github.com/CharlesShan-hub/csman

- 跨平台：Windows / Linux（Linux 为实验性支持）
- 命令行（typer + rich）+ 图形界面（CustomTkinter）双形态
- 密码存系统凭据管理器（keyring），SSH 自动输密码
- 连接全局注册一份，项目按名字引用，公共项目不用重复配置
- 单条资源可导出 / 导入 YAML，换台机器或发给同事都能直接用
- GUI 是「纯壳」：数据直读 yaml（快），动作全部通过子进程调用 csman 命令（校验与副作用与命令行一致）

| 空状态：先选一个项目 | 项目详情：脚本、链接、打开方式 |
|---|---|
| ![空状态](assets/blue.png) | ![项目详情](assets/green.png) |

> 截图用的是「竹青」主题；设置里还有玄青、黛绿、米白三套配色，深浅色都能切。

## 安装

```bash
# Python >= 3.10（Windows / Linux）
git clone https://github.com/CharlesShan-hub/csman
cd csman
pip install -e .[dev]
```

Linux（实验性支持）：还需要 Tk（如 `sudo apt install python3-tk`）和 keyring 后端（Secret Service / KWallet）；复制密码依赖 `xclip` / `xsel`（X11）或 `wl-clipboard`（Wayland）。脚本会在自动探测到的终端（GNOME Terminal / Konsole / Xfce Terminal / xterm 等）里用 bash 运行。Linux 实测、macOS 与跨平台打包计划见 [todo.md](todo.md)。

Windows 便携版（exe）：把 `dist\csman` 解压到固定目录，双击 `csman.exe` 直接打开 GUI；在 ⚙ 设置 →「命令行」点「加入 PATH」，新开终端就能用 `csman xxx`。

## 快速上手

```bash
# 注册项目（名字唯一）
csman project-add 合环 D:\project\work\hehuan\backend\hehuan

# 列出项目（--json 供脚本/GUI 消费）
csman project-list
csman project-list --json

# 新终端窗口运行脚本（自动读取项目 justfile 的 recipes）
csman run 合环 all-up

# GUI 里隐藏 / 取消隐藏脚本（只影响显示，run 仍可运行）
csman script-hide 合环 deploy
csman script-show 合环 deploy

# 给脚本写备注（GUI 里悬浮脚本时显示在底部状态栏）
csman script-note 合环 deploy --text "部署到测试环境"

# SSH：连接全局注册，项目按名字引用（密码存凭据管理器，自动输密码）
csman connection-add 小院 sysuser 10.15.50.133:5022
csman project-connection-add 合环 小院
csman ssh 合环 --conn 小院

# 浏览器打开链接（内网系统 / Git 仓库 / 文档 / Jira）
csman site-add 合环 后台 http://192.168.1.5:8080
csman site 合环 后台

# 隧道：登记 frpc 配置，一键在新终端启动 frpc
csman tunnel-add 合环 内网 --config frpc.toml
csman tunnel-start 合环 内网
csman tunnel-remove 合环 内网

# 数据库备忘（只记录，不连库）
csman db-add 合环 主库 --kind MySQL --host 10.15.50.133 --port 3306 --database hehuan --user root
csman db-list 合环
csman db-copy-address 合环 主库
csman db-copy-password 合环 主库

# 密码簿（先声明键名，再存值；值存凭据管理器）
csman secret add 合环 数据库密码 --desc 生产库
csman secret copy 合环 数据库密码

# 编辑器打开项目
csman open 合环
```

> 示例路径是 Windows 写法，Linux 换成自己的路径；脚本命令按项目实际使用的 shell 写。

## 全局连接

连接（host / port / 用户 / 密码）只在全局注册表里存一份，项目只保存连接名。多个项目连同一台服务器时，改一次全局连接，所有引用项目立即生效。

```bash
csman connection-add 蓟州3688 admin 10.31.0.188:35520   # 添加（密码隐藏输入）
csman connection-list                                   # 查看，含引用项目
csman connection-edit 蓟州3688 --user root               # 修改（不带选项看当前配置）
csman connection-edit 蓟州3688 --name 蓟州3688-新         # 重命名，项目引用自动同步
csman connection-copy-password 蓟州3688                  # 复制密码
csman connection-remove 蓟州3688                         # 移出（密码一起删）

csman project-connection-add 合环 蓟州3688               # 项目引用
csman project-connection-remove 合环 蓟州3688            # 取消引用（不删全局连接）
```

- 仍被项目引用的全局连接默认不允许删除；确认要删请加 `--force`，会同时从所有项目摘除引用。
- 连接密码统一存凭据管理器的 `csman/_connections` 服务下，所有引用项目共用一份。

## 数据库备忘

不是数据库客户端，也不建连接：只是把「这个项目用了什么库、地址、账号、密码」记下来，方便以后查和复制。适合交给 Navicat 管理连接、而 csman 只做项目上下文备忘的用法。

```bash
csman db-add 合环 主库 --kind MySQL --host 10.15.50.133 --port 3306 --database hehuan --user root --note 生产只读
csman db-list 合环                                    # 表格：名字 / 类型 / 地址 / 用户 / 密码 / 备注
csman db-edit 合环 主库 --port 3307                    # 不带选项时显示当前配置；--port 0 清除端口
csman db-copy-address 合环 主库                       # 复制 host:port/库名
csman db-copy-password 合环 主库                      # 复制密码
csman db-remove 合环 主库                             # 移出备忘（密码一起删）
```

- 备忘名在项目内唯一，字段都可以留空（比如 SQLite 只填库名）
- 密码不落盘，存凭据管理器 `csman/<项目>` 的 `db:<名字>` 键下，项目改名时一起迁移
- GUI 里在「数据库」卡片直接添加、编辑、复制地址和密码

## 密钥（密码簿）

项目里先声明键名，值存系统凭据管理器；GUI 详情页的「密钥」卡片可以直接添加、看备注、复制和移除，不用回命令行。

```bash
csman secret add 合环 数据库密码 --desc 生产库      # 声明键名并输入密码
csman secret edit 合环 数据库密码 --desc 只读账号    # 改备注；--value 改密码，--clear 清密码
csman secret list 合环                              # 键名 / 备注 / 是否已设置
csman secret copy 合环 数据库密码                   # 复制密码
csman secret remove 合环 数据库密码                 # 移除声明并删除密码
```

## 打开方式与默认编辑器

项目可以配置多个命名「打开方式」，每个指定用哪个编辑器打开哪个目录（适合前后端分离、目录不是 justfile 所在目录的项目）：

```bash
# --dir 支持相对项目路径或绝对路径；--editor 留空 = 用全局默认编辑器
csman open-add 合环 前端 --editor Trae --dir web
csman open-add 合环 后端 --dir .
csman open 合环 前端          # 显式指定
csman open 合环              # 缺省时按回退链挑一个
```

默认两级，都用**勾选**表达：

- **全局默认编辑器**：设置面板编辑器列表里，勾谁谁默认（`csman config editor <名字或路径>`）
- **项目默认打开方式**：项目详情「打开方式」列表里勾选（`csman open-default <项目> <名字>`，`--clear` 清除）

`csman open <项目>` 不带名字时的回退链：项目默认（default_open）→ 名为 `default` 的项 → 唯一一项 → 多个时列出候选让你选。

编辑器注册表支持多个编辑器/IDE（如 Trae、TraeCN、VSCode），路径可以直接给可执行文件；Windows 下也可以是 `.lnk` 快捷方式或含快捷方式的文件夹：

```bash
csman editor-add TraeCN D:\program\traecn\Trae CN.exe
csman editor-list
csman editor-edit TraeCN --path <新路径>
csman editor-remove TraeCN
```

## 全局设置

```bash
csman config editor <名字或路径>   # 全局默认编辑器
csman config logo <图标名>         # 窗口图标，不带参数可看全部可选
csman config appearance [模式] [主题]  # 深色 / 浅色 / 跟随系统，如 light 竹青
csman config terminal [终端名]      # 新终端类型（Windows：wt / pwsh / powershell / cmd / wsl；Linux：auto 等）
csman config show [--json]
```

GUI 里点侧栏顶部 ⚙ 打开设置面板：全局连接管理（＋ / ✎ / ✕，支持搜索，连接名和字段都可改，修改同步到所有引用项目，编辑时可勾选清除已存密码）、编辑器管理（勾选＝全局默认）、行内操作（勾选哪些动作直接显示在资源行尾，箭头调顺序，可一键恢复默认）、界面（深色 / 浅色 / 跟随系统，玄青 / 黛绿 / 竹青 / 米白 四套配色，切换后自动重启生效）、图标（内置 20 个，点一下立即切换）、命令行（新终端类型随平台变化；Windows 可一键加入 / 移除用户 PATH）、备份与恢复、介绍（品牌横幅、版本、简介与 GitHub 仓库入口）。

图标素材来自 iconfont 的[猫猫合集](https://www.iconfont.cn/collections/detail?spm=a313x.user_detail.i1.dc64b3430.4f813a815amtmt&cid=53057)，设置面板里也放了入口，觉得好看可以去原帖支持作者。

![图标设置](assets/cat.png)

## 行内操作与 YAML 分享

资源行的行尾放什么、`…` 菜单里收什么，可以按自己的习惯改。设置 →「行内操作」里按资源类型分组列出全部动作：勾选 = 直接显示在行尾，不勾 = 收进 `…`；每项右侧的上下箭头调先后顺序，改完立即生效。弄乱了点「恢复默认」即可回到初始布局。

```bash
csman config row-action connection.edit on     # 让「修改 SSH 信息」显示在 SSH 行尾
csman config row-action connection.edit off    # 收回「…」
csman config row-action-move connection.edit up
csman config row-action-reset                  # 恢复默认
```

单条资源支持 YAML 导出 / 导入，适合发给同事或换机器：

```bash
# GUI：资源行「…」→ 导出 YAML，内容（含明文密码）直接进剪贴板
# GUI：资源行「…」→ 导入 YAML，或项目卡「+」→ 从 YAML 导入（空项目也能用）
```

- 支持 SSH 连接、数据库、密钥、链接、隧道、打开方式六种类型
- 导出的就是普通 YAML，对方没装 csman 也能直接看；装了就在对应位置粘贴导入
- 导入时会自动读取剪贴板，按 `type` 识别类型并写入当前项目

## 备份与恢复

导出的 `.csmanbak` 是一个整体加密的文件（AES-256-GCM + PBKDF2-SHA256），里面包含全部配置 yaml 和已登记的密码：项目密钥、数据库密码、全局连接密码。文件头有一个**明文**口令提示字段，方便日后回忆口令，但口令本身不会保存；口令忘了就解不开。

```bash
csman backup                            # 导出到当前目录，提示输入两遍口令
csman backup -o D:\备份\csman.csmanbak --hint "常用那个"   # 指定路径与口令提示
csman backup-info csman.csmanbak        # 只看时间 / 版本 / 提示，不需要口令
csman restore csman.csmanbak            # 恢复（覆盖前自动留底）
```

- GUI：⚙ 设置面板底部「导出加密备份 / 从备份恢复」，文件选择、口令、提示都在弹窗里完成
- 恢复会先把当前 yaml 复制到 `~/.csman/restore-bak-时间戳/`，再覆盖；密码写回系统凭据管理器
- 只导出“已登记”的密码（项目密钥、数据库、连接）；直接用 `secret set` 设置但未在项目里声明的键不在备份范围内
- 口令通过环境变量 `CSMAN_BACKUP_PASSWORD` 传给子进程（GUI 用这条），避免出现在命令行参数里

## 项目体检

检查注册表里“点了还能不能用”：项目目录、打开方式目录、打开方式编辑器、编辑器路径、全局默认编辑器、数据库备忘是否缺地址。只查本地路径，不发网络请求。

```bash
csman doctor               # 全部项目
csman doctor 合环          # 单个项目
csman doctor --json        # 供 GUI / 脚本消费；有错误时退出码为 1
```

- GUI：侧栏顶部 🩺 一键体检，结果列表可「定位」到对应项目，也可复制清单
- 脚本列表本来就是每次读取 justfile 现解析、现填充，这里只检查 justfile 是否存在
- 判断编辑器是否可用时，与 `runner.resolve_editor` 一致：注册表 → PATH → 直接路径 → 常见安装位置

## 图形界面

```bash
csman gui        # 直接打开；裸 csman 也会直接打开它
```

- 左侧：搜索 + 按分组的项目列表，＋ 添加项目，🩺 体检，⚙ 设置，⟳ 刷新
- 右侧详情（卡片式）：
  - 顶部项目卡：分组、路径、编辑器打开 / 打开目录 / 修改信息 / 移出项目
  - 脚本：三列网格，新窗口运行；右键脚本可「添加 / 编辑备注」或「隐藏」，悬浮时底部状态栏显示备注（没有备注则显示命令），卡片右上角眼睛按钮切换显示 / 隐藏已隐藏脚本（只影响 GUI，`csman run` 仍可运行）；没有脚本时显示提示
  - 连接：＋ 从已保存的全局连接里选；行内终端图标直接 SSH、钥匙图标复制密码；「…」里可复制手动连接命令、修改 SSH 信息（同步所有引用项目）、导出 / 导入 YAML、移出项目
  - 数据库：备忘列表（类型 / 地址 / 用户 / 备注），行内复制地址、复制密码；「…」里编辑、导出 / 导入 YAML、移出；只记录不连库
  - 链接：记录内网系统 / Git 仓库 / 文档 / Jira，行内打开；「…」里修改、导出 / 导入 YAML、移出
  - 隧道：登记 frpc 配置文件（相对项目或绝对路径），行内一键在新终端启动 frpc；「…」里导出 / 导入 YAML、移出
  - 密钥：项目密码键值，行内复制密码；「…」里改备注、导出 / 导入 YAML、移除；＋ 添加时可直接录入密码
  - 打开方式：节标题旁 ＋ 添加，行首勾选框 = 项目默认，行内文件夹图标直接打开；「…」里修改、导出 / 导入 YAML、移出
  - 行尾放哪些图标、哪些收进「…」以及先后顺序，都能在 设置 →「行内操作」里改
- 所有子进程调用都在后台线程执行；详情面板按项目缓存，切换已看过的项目不再重建
- 搜索有 150ms 防抖；脚本网格在当前帧画完后异步填充，避免首次打开卡顿

## 打包成 exe（Windows）

```powershell
pip install pyinstaller
just package                    # 等价于 build.ps1，产出 dist\csman\csman.exe（onedir）
```

- 双击 `csman.exe` = 裸 csman，直接打开 GUI（双击产生的控制台窗口会自动隐藏；从终端启动则保留）
- 打包版自带完整 CLI / GUI；数据仍在 `~/.csman/` 与系统凭据管理器
- `assets/logos` 下的全部图标会一并打包，exe 自身图标自动用**当前设置里选中的那个**（`build.ps1` 现读配置生成），不用手动换 ico
- 运行中在设置里切换图标，主窗口和已打开的弹窗会立即换；资源管理器里 exe 的文件图标要重新打包才会变（Windows 不允许改正在运行的程序文件）
- Linux / macOS 打包尚未实现，计划见 [todo.md](todo.md)

## 数据存储

| 文件 | 内容 |
|---|---|
| `~/.csman/projects.yaml` | 项目注册表（脚本、连接引用、打开方式、链接、隧道、数据库备忘、密钥声明等） |
| `~/.csman/connections.yaml` | 全局连接注册表（host / port / 用户） |
| `~/.csman/editors.yaml` | 编辑器注册表 |
| `~/.csman/config.yaml` | 全局配置（editor、terminal、appearance、logo、groups、row_actions 等） |
| `~/.csman/askpass.bat / askpass.sh` | SSH 自动输密码辅助脚本（按平台生成） |
| `~/.csman/restore-bak-*/` | 恢复备份前自动留底的旧配置 |
| 系统凭据管理器 | 所有密码（keyring；Windows Credential Manager / Linux Secret Service；项目密码 `csman/<项目>`，数据库密码键 `db:<名字>`，连接密码 `csman/_connections`） |

注册表写入采用临时文件 + 原子替换，进程中断不会留下半截 yaml。

yaml 惯例：简单字段存纯字符串（如打开方式只配目录时），多字段存 dict。

## 代码结构

```
src/csman/
├── cli/          命令行包（typer）
│   ├── __init__.py  入口：组装命令、回调、help / gui
│   ├── base.py      共享上下文：app、console、通用助手
│   ├── project.py / connection.py / site.py / database.py
│   └── open.py / editor.py / secret.py / config.py / backup.py / health.py
├── models.py     数据模型（Project / Script / Connection / OpenTarget / Site / Database / Editor）+ 共用序列化/排序
├── backend.py    GUI 共享接口：读直读 yaml、写走 csman 子进程
├── registry.py   项目注册表读写（projects.yaml），连接引用解析
├── connections.py 全局连接注册表（connections.yaml）
├── storage.py    注册表原子写入
├── winenv.py     Windows 用户 PATH 增删、双击时隐藏控制台（非 Windows 为空操作）
├── assets.py     GUI 图标定位、列表与回退（源码 / 打包两种路径）
├── themes.py     界面主题目录（深浅模式、四套配色与解析）
├── backup.py     加密备份与恢复（.csmanbak）
├── health.py     项目体检（目录 / 编辑器 / 打开方式是否失效）
├── editors.py    编辑器注册表（editors.yaml）
├── config.py     全局配置（config.yaml）
├── row_actions.py 资源行动作目录与行内 / 菜单配置解析
├── discovery.py  justfile 发现与解析
├── runner.py     跨平台新终端窗口执行命令 / 打开编辑器 / 浏览器 / SSH
├── secrets.py    密码存取（keyring 懒导入；Windows 下 ctypes 直查凭据管理器，其它平台回退 keyring）
└── gui/
    ├── app.py          主窗口组装、状态栏、体检、设置、项目增删
    ├── sidebar.py      左侧项目列表与搜索
    ├── detail/         右侧项目详情（panel 布局、scripts 脚本区、resources 资源行）
    ├── actions.py      详情卡片上的动作与弹窗
    ├── dialogs.py      弹窗门面（保持原有导入路径）
    ├── dialog_base.py  FormDialog 通用表单基类与弹窗辅助
    ├── dialog_forms.py 各业务弹窗
    ├── settings/       设置面板（dialog 外壳 + pages/ 各设置页）
    ├── message.py      提示 / 确认弹窗（替代系统 messagebox）
    └── theme.py        按当前主题导出颜色常量
```

## 开发与测试

```bash
python -m pytest tests/ -q    # 测试覆盖注册表/全局连接/数据库备忘/密钥/加密备份/体检/解析/编辑器/打开方式/链接/SSH askpass/主题
```

GUI 依赖已注册的 csman 命令，开发时先 `pip install -e .[dev]`。

## 当前进度

- [x] **M1 数据层 + CLI**：项目注册/重命名/编辑/移出、脚本运行、SSH 连接与密码、链接、密钥簿
- [x] **M2 GUI 主界面**：项目列表/详情、脚本一键运行、连接/链接管理、状态栏
- [x] **M3 GUI 增强**：打开方式（多编辑器多目录）、编辑器增删改查、设置面板、勾选式默认（全局默认编辑器 + 项目默认打开方式）、节标题 ＋ 按钮、脚本一行三个、界面异步化提速
- [x] **M5 打包**：PyInstaller onedir exe（build.ps1），含完整 CLI / GUI
- [x] **M6 全局连接**：连接全局注册、项目按名字引用、密码集中存储、删除引用保护
- [x] **M7 数据库备忘**：项目内记录库类型 / 地址 / 账号 / 密码 / 备注，一键复制地址与密码（不连库）
- [x] **M8 项目速查补全**：GUI 密钥卡片、项目备注支持多行、站点放宽为链接（Git 仓库 / 文档 / Jira 等）
- [x] **M9 加密备份**：`.csmanbak` 口令加密（含密码 + 明文口令提示），GUI 设置面板一键导出 / 恢复
- [x] **M10 项目体检**：目录 / justfile / 打开方式 / 编辑器失效检查，`doctor` 命令 + GUI 🩺 结果面板
- [x] **M11 安装与终端**：双击 exe 直接 GUI（自动隐藏控制台）、设置面板一键加入 / 移除用户 PATH、新终端可选 Windows Terminal / PowerShell / cmd；Linux 自动探测终端模拟器（实验性）
- [x] **M12 界面主题**：设置「界面」页，深色 / 浅色 / 跟随系统，玄青 / 黛绿 / 竹青 / 米白 四套配色，切换后自动重启并回到设置页
- [x] **M13 介绍页**：设置面板新增「介绍」，展示当前图标、版本、简介与 GitHub 入口
- [x] **M14 Linux 实验支持**：终端自动探测、`xdg-open`、编辑器探测、SSH askpass 脚本、keyring 回退；实测与打包见 [todo.md](todo.md)
- [x] **M15 行内操作与 YAML 分享**：资源行统一图标 + 「…」菜单；单条资源导出 / 导入 YAML；设置新增「行内操作」页，可勾选行尾动作、调整顺序、一键恢复默认
