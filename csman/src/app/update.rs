//! CsmanApp 的应用内更新交互：检查 GitHub 发布、下载替换与重启。

use super::*;
use crate::infra::i18n::{t, tf};

impl CsmanApp {
    /// 查询 GitHub 最新发布：查询跑在后台线程，结果回 UI。
    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            crate::infra::updater::Phase::Checking
                | crate::infra::updater::Phase::Downloading { .. }
        ) {
            return;
        }
        self.update = crate::infra::updater::Phase::Checking;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { crate::infra::updater::latest_release() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            weak.update(cx, |app, cx| {
                app.update = match result {
                    Ok(Some(info)) => crate::infra::updater::Phase::Available(info),
                    Ok(None) => crate::infra::updater::Phase::UpToDate(
                        env!("CARGO_PKG_VERSION").to_string(),
                    ),
                    Err(err) => crate::infra::updater::Phase::Failed(err),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 下载并应用更新：专用线程完成下载与替换（GPUI 执行器不适合阻塞 IO），
    /// 进度经通道回传，UI 端用定时器轮询刷新。
    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let info = match &self.update {
            crate::infra::updater::Phase::Available(info) => info.clone(),
            _ => return,
        };
        self.update = crate::infra::updater::Phase::Downloading {
            received: 0,
            total: None,
        };
        cx.notify();

        let (progress_tx, progress_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let target = crate::infra::updater::temp_zip_path();
        let url = info.download_url.clone();
        let tag = info.tag.clone();
        std::thread::spawn(move || {
            let applied = crate::infra::updater::download(&url, &target, &mut |received, total| {
                let _ = progress_tx.send((received, total));
            })
            .and_then(|()| crate::infra::updater::apply(&target).map(|(_backup, size)| size));
            let _ = done_tx.send((tag, applied));
        });

        cx.spawn(async move |weak, cx| {
            loop {
                let mut latest: Option<(u64, Option<u64>)> = None;
                while let Ok((received, total)) = progress_rx.try_recv() {
                    latest = Some((received, total));
                }
                if let Some((received, total)) = latest {
                    weak.update(cx, |app, cx| {
                        app.update = crate::infra::updater::Phase::Downloading { received, total };
                        cx.notify();
                    })
                    .ok();
                }
                if let Ok((tag, applied)) = done_rx.try_recv() {
                    weak.update(cx, |app, cx| {
                        app.update = match applied {
                            Ok(size) => crate::infra::updater::Phase::Ready { tag, size },
                            Err(err) => crate::infra::updater::Phase::Failed(err),
                        };
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
            }
        })
        .detach();
    }

    /// GitHub 连通性测试：后台线程测 api.github.com 延迟，结果回 UI。
    pub fn ping_github(&mut self, cx: &mut Context<Self>) {
        if matches!(self.ping, crate::infra::updater::PingPhase::Testing) {
            return;
        }
        self.ping = crate::infra::updater::PingPhase::Testing;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { crate::infra::updater::ping_github() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            weak.update(cx, |app, cx| {
                app.ping = match result {
                    Ok(ms) => crate::infra::updater::PingPhase::Done(ms),
                    Err(err) => {
                        app.show_toast(false, tf("app.status.ping_failed", &[("error", &err)]), cx);
                        crate::infra::updater::PingPhase::Failed(())
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 启动新版本并退出当前进程。
    pub fn restart_now(&mut self) {
        let _ = crate::infra::updater::restart();
    }

    /// 启动自愈：检查随包组件是否齐全，缺失时后台拉取同版本发布包补齐。
    /// 开发构建跳过，避免把发布包里的可执行文件覆盖到 target 下的开发产物上。
    pub fn startup_component_check(&mut self, cx: &mut Context<Self>) {
        self.components = crate::infra::updater::inspect_components();
        if cfg!(debug_assertions) {
            return;
        }
        if self.components.iter().all(|state| state.ok) {
            return;
        }
        self.repair_components(cx);
    }

    /// 拉取同版本发布包补齐缺失组件（介绍页按钮与启动自愈共用）：
    /// 下载与放置跑在后台线程，状态经通道回传，UI 端定时轮询刷新。
    pub fn repair_components(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.component_repair,
            crate::infra::updater::RepairPhase::Repairing
        ) {
            return;
        }
        self.components = crate::infra::updater::inspect_components();
        if self.components.iter().all(|state| state.ok) {
            self.component_repair = crate::infra::updater::RepairPhase::Idle;
            cx.notify();
            return;
        }
        self.component_repair = crate::infra::updater::RepairPhase::Repairing;
        cx.notify();

        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done_tx.send(crate::infra::updater::repair_components());
        });

        cx.spawn(async move |weak, cx| {
            loop {
                match done_rx.try_recv() {
                    Ok(result) => {
                        weak.update(cx, |app, cx| {
                            app.components = crate::infra::updater::inspect_components();
                            app.component_repair = match result {
                                Ok(labels) if labels.is_empty() => {
                                    crate::infra::updater::RepairPhase::Idle
                                }
                                Ok(labels) => {
                                    let joined = labels.join(t("app.update.label_separator"));
                                    crate::infra::updater::RepairPhase::Done(tf(
                                        "app.update.components_repaired",
                                        &[("labels", &joined)],
                                    ))
                                }
                                Err(err) => crate::infra::updater::RepairPhase::Failed(err),
                            };
                            cx.notify();
                        })
                        .ok();
                        return;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        weak.update(cx, |app, cx| {
                            app.component_repair = crate::infra::updater::RepairPhase::Failed(
                                t("app.update.repair_thread_exited").into(),
                            );
                            cx.notify();
                        })
                        .ok();
                        return;
                    }
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
            }
        })
        .detach();
    }
}
