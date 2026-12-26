//! CsmanApp 的安装引导交互：路径输入框、目录选择与执行安装。

use std::path::PathBuf;

use gpui::{App, AppContext, Context, PathPromptOptions};

use super::*;
use crate::infra::i18n::{t, tf};
use crate::ui::input::TextInput;

impl CsmanApp {
    /// 安装页的两个路径输入框，首次渲染时创建。
    pub fn ensure_install_inputs(&mut self, cx: &mut Context<Self>) {
        if self.install_dir_input.is_none() {
            let suggested = crate::infra::install::suggested_install_dir();
            self.install_dir_input = Some(cx.new(|cx| {
                TextInput::new(
                    t("app.install.install_dir_placeholder"),
                    suggested.display().to_string(),
                    cx,
                )
            }));
        }
        if self.install_data_dir_input.is_none() {
            self.install_data_dir_input =
                Some(cx.new(|cx| TextInput::new(t("app.install.data_dir_placeholder"), "", cx)));
        }
    }

    fn install_dir(&self, cx: &App) -> PathBuf {
        self.install_dir_input
            .as_ref()
            .map(|input| PathBuf::from(input.read(cx).content().trim().to_string()))
            .unwrap_or_else(crate::infra::install::suggested_install_dir)
    }

    fn install_data_dir(&self, cx: &App) -> Option<PathBuf> {
        if self.install_use_default_data {
            return None;
        }
        self.install_data_dir_input
            .as_ref()
            .map(|input| PathBuf::from(input.read(cx).content().trim().to_string()))
            .filter(|path| !path.as_os_str().is_empty())
    }

    /// 「直接开始用」：在当前位置就地使用，写一个最小安装标记（下次不再引导）。
    pub fn start_here(&mut self, cx: &mut Context<Self>) {
        let _ = crate::infra::install::write_marker(
            &crate::infra::install::exe_dir(),
            &crate::infra::install::InstallMarker {
                version: env!("CARGO_PKG_VERSION").to_string(),
                ..Default::default()
            },
        );
        self.install_mode = false;
        cx.notify();
    }

    pub fn toggle_install_data_choice(&mut self, use_default: bool, cx: &mut Context<Self>) {
        self.install_use_default_data = use_default;
        cx.notify();
    }

    pub fn toggle_install_add_path(&mut self, on: bool, cx: &mut Context<Self>) {
        self.install_add_path = on;
        cx.notify();
    }

    pub fn toggle_install_copy_data(&mut self, on: bool, cx: &mut Context<Self>) {
        self.install_copy_data = on;
        cx.notify();
    }

    pub fn pick_install_dir(&mut self, cx: &mut Context<Self>) {
        self.pick_directory(cx, |app, path, cx| {
            if let Some(input) = &app.install_dir_input {
                input.update(cx, |input, cx| {
                    input.set_content(&path.display().to_string(), cx)
                });
            }
        });
    }

    pub fn pick_data_dir(&mut self, cx: &mut Context<Self>) {
        self.pick_directory(cx, |app, path, cx| {
            app.install_use_default_data = false;
            if let Some(input) = &app.install_data_dir_input {
                input.update(cx, |input, cx| {
                    input.set_content(&path.display().to_string(), cx)
                });
            }
        });
    }

    fn pick_directory(
        &mut self,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t("app.install.pick_dir_prompt").into()),
        });
        cx.spawn(async move |weak, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            if let Some(path) = picked {
                weak.update(cx, |app, cx| {
                    on_pick(app, path, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 「安装到本机」：复制自身 + 写标记（+ PATH + 数据迁移），然后启动安装版退出。
    pub fn run_install(&mut self, cx: &mut Context<Self>) {
        if self.install_busy.is_some() {
            return;
        }
        let install_dir = self.install_dir(cx);
        let data_dir = self.install_data_dir(cx);
        let add_path = self.install_add_path;
        let copy_data = self.install_copy_data;

        if install_dir.as_os_str().is_empty() {
            self.install_error = Some(t("app.install.install_dir_required").to_string());
            cx.notify();
            return;
        }

        // 安装前的实际数据目录（当前进程还没有自定义标记，通常是 ~/.csman）
        let legacy_dir = crate::infra::install::current_data_dir();
        let legacy_has_data = legacy_dir.join("projects.yaml").is_file();

        match (|| -> Result<(), String> {
            crate::infra::install::install_into(
                &install_dir,
                data_dir
                    .as_deref()
                    .map(|p| p.display().to_string())
                    .as_deref(),
                add_path,
            )?;
            if let Some(target) = &data_dir
                && copy_data
                && legacy_has_data
            {
                crate::infra::install::copy_data_files(&legacy_dir, target)?;
            }
            Ok(())
        })() {
            Ok(()) => {
                let exe = install_dir.join("csman.exe");
                let _ = crate::infra::install::launch_and_exit(&exe);
                // spawn 失败才走到这里
                self.install_error = Some(t("app.install.launch_failed").to_string());
                cx.notify();
            }
            Err(err) => {
                self.install_error = Some(err);
                cx.notify();
            }
        }
    }

    /// 设置 · 存储：勾选「把现有数据复制到新目录」。
    pub fn toggle_storage_copy_data(&mut self, on: bool, cx: &mut Context<Self>) {
        self.storage_copy_data = on;
        cx.notify();
    }

    /// 设置 · 存储：选择新的数据目录，暂存待二次确认。
    pub fn change_data_dir(&mut self, cx: &mut Context<Self>) {
        let old = crate::infra::install::current_data_dir();
        self.pick_directory(cx, move |app, target, cx| {
            if target == old {
                app.status = t("app.install.data_dir_unchanged").into();
            } else {
                app.confirm_data_dir = Some(target);
            }
            cx.notify();
        });
    }

    /// 确认修改数据目录：可选迁移数据，写入 install.json（重启后生效）。
    pub fn confirm_data_dir(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.confirm_data_dir.take() else {
            return;
        };
        self.apply_data_dir(target, cx);
    }

    /// 取消修改数据目录。
    pub fn cancel_data_dir(&mut self, cx: &mut Context<Self>) {
        self.confirm_data_dir = None;
        cx.notify();
    }

    fn apply_data_dir(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let old = crate::infra::install::current_data_dir();
        if target == old {
            self.status = t("app.install.data_dir_unchanged").into();
            cx.notify();
            return;
        }
        let outcome = (|| -> Result<usize, String> {
            std::fs::create_dir_all(&target).map_err(|e| {
                tf(
                    "app.install.create_dir_failed",
                    &[("error", &e.to_string())],
                )
            })?;
            let mut copied = 0;
            if self.storage_copy_data && old.join("projects.yaml").is_file() {
                copied = crate::infra::install::copy_data_files(&old, &target)?;
            }
            let mut marker = crate::infra::install::read_marker().unwrap_or_default();
            marker.data_dir = Some(target.display().to_string());
            crate::infra::install::write_marker(&crate::infra::install::exe_dir(), &marker)?;
            Ok(copied)
        })();
        let (ok, text) = match outcome {
            Ok(0) => (
                true,
                tf(
                    "app.install.data_dir_changed",
                    &[("path", &target.display().to_string())],
                ),
            ),
            Ok(copied) => (
                true,
                tf(
                    "app.install.data_dir_changed_with_copy",
                    &[
                        ("path", &target.display().to_string()),
                        ("count", &copied.to_string()),
                    ],
                ),
            ),
            Err(err) => (false, err),
        };
        self.show_toast(ok, text, cx);
        cx.notify();
    }

    /// 设置 · 存储：选择移动目标后先暂存，等用户在页面上二次确认。
    // 仅存储页（非 macOS 平台的区块）调用
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn move_install(&mut self, cx: &mut Context<Self>) {
        let current = crate::infra::install::exe_dir();
        self.pick_directory(cx, move |app, target, cx| {
            if target == current {
                app.status = t("app.install.already_installed_here").into();
            } else {
                app.confirm_move_install = Some(target);
            }
            cx.notify();
        });
    }

    /// 确认执行移动：整个文件夹复制 → 启动新位置 → 延迟删除旧目录。
    pub fn confirm_move(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.confirm_move_install.take() else {
            return;
        };
        let old = crate::infra::install::exe_dir();
        // PATH 先清旧条目，搬完再加新条目
        let _ = crate::infra::path_env::toggle_user_path(&old, false);
        match crate::infra::install::move_install_to(&old, &target) {
            Ok(_) => {
                let _ = crate::infra::path_env::toggle_user_path(&target, true);
                if self.storage_remove_old {
                    // 启动新位置 → 安排删除旧目录 → 退出；成功不会返回到这里
                    match crate::infra::install::move_and_replace(&old, &target.join("csman.exe")) {
                        Ok(()) => {}
                        Err(err) => {
                            self.show_toast(
                                false,
                                tf(
                                    "app.install.moved_but_cleanup_failed",
                                    &[("path", &target.display().to_string()), ("error", &err)],
                                ),
                                cx,
                            );
                            cx.notify();
                        }
                    }
                    return;
                }
                self.show_toast(
                    true,
                    tf(
                        "app.install.moved_manual_start",
                        &[("path", &target.display().to_string())],
                    ),
                    cx,
                );
                cx.notify();
            }
            Err(err) => {
                self.show_toast(false, err, cx);
                cx.notify();
            }
        }
    }

    /// 取消移动安装。
    pub fn cancel_move(&mut self, cx: &mut Context<Self>) {
        self.confirm_move_install = None;
        cx.notify();
    }

    /// 设置 · 存储：在文件管理器中打开当前安装目录。
    pub fn open_install_dir(&mut self, cx: &mut Context<Self>) {
        let dir = crate::infra::install::exe_dir();
        let (ok, text) = match crate::infra::install::open_in_file_manager(&dir) {
            Ok(()) => (
                true,
                tf(
                    "app.install.install_dir_opened",
                    &[("path", &dir.display().to_string())],
                ),
            ),
            Err(err) => (false, err),
        };
        self.show_toast(ok, text, cx);
        cx.notify();
    }

    /// 设置 · 存储：在文件管理器中打开当前数据目录。
    pub fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        let dir = crate::infra::install::current_data_dir();
        let (ok, text) = match crate::infra::install::open_in_file_manager(&dir) {
            Ok(()) => (
                true,
                tf(
                    "app.install.data_dir_opened",
                    &[("path", &dir.display().to_string())],
                ),
            ),
            Err(err) => (false, err),
        };
        self.show_toast(ok, text, cx);
        cx.notify();
    }

    /// 设置 · 存储：勾选「移动后删除原来的目录」。
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn toggle_storage_remove_old(&mut self, on: bool, cx: &mut Context<Self>) {
        self.storage_remove_old = on;
        cx.notify();
    }
}
