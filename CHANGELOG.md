# 更新日志

本文件记录 csman 的所有重要变更，格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [未发布]

### 新增

- 数据库备忘：在项目里记录使用的数据库（类型 / 地址 / 端口 / 库名 / 用户 / 密码 / 备注），只做备忘，不连库
  - 命令：`db-add` / `db-list` / `db-edit` / `db-remove` / `db-copy-address` / `db-copy-password`
  - 密码存凭据管理器 `csman/<项目>` 的 `db:<名字>` 键，项目改名时一起迁移
  - 删除备忘时同步删除密码
- GUI 详情页新增「数据库」卡片：添加 / 编辑弹窗（类型可选可输），行内复制地址、复制密码
- GUI 新增「密钥」卡片：直接添加密钥、录入 / 复制密码、改备注、移除（同步删除凭据管理器里的密码）
- 新增 `secret add` / `secret edit` / `secret remove` 命令，项目管理里可直接声明和移除密钥
- 项目备注支持多行，用于记录注意事项、部署说明等；GUI 详情卡片自动换行展示
- 「站点」文案放宽为「链接」，同一套能力记录内网系统、Git 仓库、文档、Jira 等任意网址（命令仍是 `site-*`）
- 加密备份与恢复（`.csmanbak`）
  - AES-256-GCM + PBKDF2-SHA256 口令加密，备份包含配置 yaml 与已登记的密码
  - 文件头提供明文口令提示字段，口令本身不保存
  - 命令：`backup` / `backup-info` / `restore`
  - GUI 设置面板新增「备份与恢复」：导出加密备份、从备份恢复
  - 恢复前自动把当前配置留底到 `~/.csman/restore-bak-时间戳/`
  - 口令经环境变量传给子进程，避免出现在命令行参数里
- 项目体检：检查项目目录、justfile、打开方式目录、打开方式编辑器、编辑器 exe、全局默认编辑器、数据库地址缺失
  - 命令：`csman doctor [项目] [--json]`
  - GUI 侧栏 🩺 一键体检，结果可定位到项目、复制清单
- GUI 默认弹窗换成与深色主题一致的卡片弹窗（提示 / 警告 / 错误 / 确认）：无系统标题栏、圆角卡片、可拖动，文件选择仍是系统原生对话框
- 安装与终端
  - 双击 `csman.exe` 直接打开 GUI，并自动隐藏双击产生的控制台窗口（从终端启动不受影响）
  - GUI 设置面板新增「命令行」：一键加入 / 移除用户 PATH，加入后新终端可直接运行 `csman`
  - 新终端类型可选 Windows Terminal / PowerShell / cmd，命令为 `csman config terminal [wt|powershell|cmd]`
- GUI 图标
  - 内置 20 个猫咪图标，默认「牛奶猫」
  - 设置面板新增「图标」页，点一下立即切换；配置项 `logo`，命令 `csman config logo [名字]`
  - 切换后主窗口、任务栏和已打开的弹窗立即换图标
  - 打包时把 `assets/logos` 全部打进 exe，exe 图标自动使用当前选中的图标
  - 图标素材来自 iconfont「猫猫合集」，设置面板内保留原帖链接入口
- 版本号提升到 0.2.0

### 重构

- GUI 设置面板改为左侧分类导航 + 右侧内容的两栏布局（连接 / 编辑器 / 图标 / 命令行 / 备份与恢复），不再竖着堆成一长条

- 拆分过大的 `cli.py`，改为与 `gui/` 对称的 `cli/` 包：入口 `__init__.py`、共享上下文 `base.py`，命令按业务拆到 `project.py` / `connection.py` / `site.py` / `database.py` / `open.py` / `editor.py` / `secret.py` / `config.py`
- 去掉命令里重复的 `from . import secrets` 懒导入，以及 `project-list` 的多余包装函数
- 命令行为、帮助文本与输出保持不变

## [0.1.0] - 2026-11-30

首个公开版本：命令行 + 图形界面双形态，连接全局注册、密码集中存储。

### 新增

- 项目注册表：注册 / 重命名 / 编辑 / 移出项目，按分组展示
- 脚本管理：自动发现项目 justfile 的 recipes，一键在新终端窗口运行
- 全局连接：连接（host / port / 用户 / 密码）只在全局注册一份，项目按名字引用
  - 连接改名自动同步所有引用项目
  - 连接密码统一存 Windows 凭据管理器（`csman/_connections`），项目共用一份
  - 仍被项目引用的连接默认禁止删除，`--force` 可强制摘除
- SSH：读取全局连接，自动输入密码（askpass 辅助脚本）
- 打开方式：一个项目可配置多个「编辑器 + 目录」组合，支持相对 / 绝对路径
- 编辑器注册表：支持多个编辑器 / IDE，可填 exe、`.lnk` 快捷方式或含快捷方式的目录
- 双击式默认：全局默认编辑器 + 项目默认打开方式，`csman open` 按回退链选择
- 站点：保存常用 URL，一键用浏览器打开
- 密码簿：任意键值密码存取，一键复制到剪贴板
- 图形界面（CustomTkinter）
  - 左侧搜索 + 分组项目列表，右侧卡片式详情
  - 脚本三列网格、连接 / 站点 / 打开方式行内操作
  - 所有子进程调用放后台线程，详情面板按项目缓存
  - 搜索 150ms 防抖，脚本网格异步填充，减少卡顿
  - 设置面板：全局连接管理（增删改、搜索、清除已存密码）、编辑器管理
  - 侧栏底部 GitHub 仓库入口
- 命令行：`project-add` / `project-list` / `project-edit` / `project-remove` / `run` /
  `connection-*` / `project-connection-*` / `ssh` / `site-*` / `secret` / `open-*` /
  `editor-*` / `config` / `gui`
- `--json` 输出，供脚本与 GUI 消费
- PyInstaller onedir 打包（`just package` / `build.ps1`），产出自带完整 CLI / GUI 的 `csman.exe`

### 说明

- 注册表写入采用临时文件 + 原子替换，进程中断不会留下半截 yaml
- 数据存放于 `~/.csman/`（`projects.yaml`、`connections.yaml`、`editors.yaml`、`config.yaml`）
- GUI 只做壳：数据直读 yaml，写操作一律通过子进程调用 csman 命令，保证与命令行行为一致

[未发布]: https://github.com/CharlesShan-hub/csman/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/CharlesShan-hub/csman/releases/tag/v0.1.0
