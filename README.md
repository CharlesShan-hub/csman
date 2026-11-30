# csman - 项目资源管理器

一个 Windows 下的项目管理工具：把多个工程项目的一键启动脚本、SSH 连接、密码、站点、编辑器打开方式集中管理起来。连接全局注册一份，项目按名字引用，公共项目不用重复配置。

仓库地址：https://github.com/CharlesShan-hub/csman

- 命令行（typer + rich）+ 图形界面（CustomTkinter）双形态
- 密码存 Windows 凭据管理器（keyring），SSH 自动输密码
- GUI 是「纯壳」：数据读直读 yaml（快），动作全部通过子进程调用 csman 命令（校验与副作用与命令行一致）

## 安装

```bash
# Python >= 3.10，Windows
cd d:\project\csman
pip install -e .[dev]
```

## 快速上手

```bash
# 注册项目（名字唯一）
csman project-add 合环 D:\project\work\hehuan\backend\hehuan

# 列出项目（--json 供脚本/GUI 消费）
csman project-list
csman project-list --json

# 新终端窗口运行脚本（自动读取项目 justfile 的 recipes）
csman run 合环 all-up

# SSH：连接全局注册，项目按名字引用（密码存凭据管理器，自动输密码）
csman connection-add 小院 sysuser 10.15.50.133:5022
csman project-connection-add 合环 小院
csman ssh 合环 --conn 小院

# 浏览器打开站点
csman site-add 合环 后台 http://192.168.1.5:8080
csman site 合环 后台

# 密码簿（任意键值，复制到剪贴板）
csman secret set 合环 数据库密码
csman secret copy 合环 数据库密码

# 编辑器打开项目
csman open 合环
```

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

编辑器注册表支持多个编辑器/IDE（如 Trae、TraeCN、VSCode），路径可以是 exe、`.lnk` 快捷方式或含快捷方式的文件夹：

```bash
csman editor-add TraeCN D:\program\traecn\Trae CN.exe
csman editor-list
csman editor-edit TraeCN --path <新路径>
csman editor-remove TraeCN
```

## 全局设置

```bash
csman config editor <名字或路径>   # 全局默认编辑器
csman config show [--json]
```

GUI 里点侧栏顶部 ⚙ 打开设置面板：全局连接管理（＋ / ✎ / ✕，支持搜索，连接名和字段都可改，修改同步到所有引用项目，编辑时可勾选清除已存密码）、编辑器管理（勾选＝全局默认）。

## 图形界面

```bash
csman gui        # 直接打开；裸 csman 也会直接打开它
```

- 左侧：搜索 + 按分组的项目列表，＋ 添加项目，⚙ 设置，⟳ 刷新；底部 GitHub 链接
- 右侧详情（卡片式）：
  - 顶部项目卡：分组、路径、编辑器打开 / 打开目录 / 修改信息 / 移出项目
  - 脚本：三列网格，新窗口运行；没有脚本时显示提示
  - 连接：＋ 从已保存的全局连接里选，行内连接、复制密码、✕ 移出项目（全局连接在 ⚙ 里改）
  - 站点 / 打开方式：节标题旁 ＋ 添加，行内打开、✎ 编辑、✕ 移出
  - 打开方式行首勾选框 = 项目默认
- 所有子进程调用都在后台线程执行；详情面板按项目缓存，切换已看过的项目不再重建
- 搜索有 150ms 防抖；脚本网格在当前帧画完后异步填充，避免首次打开卡顿

## 打包成 exe

```powershell
pip install pyinstaller
just package                    # 等价于 build.ps1，产出 dist\csman\csman.exe（onedir）
```

- 双击 `csman.exe` = 裸 csman，直接打开 GUI
- 打包版自带完整 CLI / GUI；数据仍在 `~/.csman/` 与 Windows 凭据管理器

## 数据存储

| 文件 | 内容 |
|---|---|
| `~/.csman/projects.yaml` | 项目注册表（脚本、连接引用、打开方式、站点等） |
| `~/.csman/connections.yaml` | 全局连接注册表（host / port / 用户） |
| `~/.csman/editors.yaml` | 编辑器注册表 |
| `~/.csman/config.yaml` | 全局配置（editor、terminal、groups、theme 等） |
| `~/.csman/askpass.bat` | SSH 自动输密码辅助脚本 |
| Windows 凭据管理器 | 所有密码（keyring；项目密码 `csman/<项目>`，连接密码 `csman/_connections`） |

注册表写入采用临时文件 + 原子替换，进程中断不会留下半截 yaml。

yaml 惯例：简单字段存纯字符串（如打开方式只配目录时），多字段存 dict。

## 代码结构

```
src/csman/
├── cli.py        命令行入口（typer），全部子命令 + --json 输出
├── models.py     数据模型（Project / Script / Connection / OpenTarget / Site / Editor）+ 共用序列化/排序
├── backend.py    GUI 共享接口：读直读 yaml、写走 csman 子进程
├── registry.py   项目注册表读写（projects.yaml），连接引用解析
├── connections.py 全局连接注册表（connections.yaml）
├── storage.py    注册表原子写入
├── editors.py    编辑器注册表（editors.yaml）
├── config.py     全局配置（config.yaml）
├── discovery.py  justfile 发现与解析
├── runner.py     新终端窗口执行命令 / 打开编辑器 / 浏览器 / SSH
├── secrets.py    密码存取（keyring 懒导入；has_value 走 ctypes 直查凭据管理器）
└── gui/
    ├── dialogs.py  FormDialog 通用表单基类 + 各业务弹窗 + 设置面板
    └── app.py      主窗口布局与动作
```

## 开发与测试

```bash
python -m pytest tests/ -q    # 12 个测试，覆盖注册表/全局连接/解析/编辑器/打开方式/站点/SSH askpass
```

GUI 依赖已注册的 csman 命令，开发时先 `pip install -e .[dev]`。

## 当前进度

- [x] **M1 数据层 + CLI**：项目注册/重命名/编辑/移出、脚本运行、SSH 连接与密码、站点、密钥簿
- [x] **M2 GUI 主界面**：项目列表/详情、脚本一键运行、连接/站点管理、状态栏
- [x] **M3 GUI 增强**：打开方式（多编辑器多目录）、编辑器增删改查、设置面板、勾选式默认（全局默认编辑器 + 项目默认打开方式）、节标题 ＋ 按钮、脚本一行三个、界面异步化提速
- [x] **M5 打包**：PyInstaller onedir exe（build.ps1），含完整 CLI / GUI
- [x] **M6 全局连接**：连接全局注册、项目按名字引用、密码集中存储、删除引用保护
