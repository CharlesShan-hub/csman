//! CsmanApp 的应用内更新交互：检查 GitHub 发布、下载替换与重启。

use super::*;

impl CsmanApp {
    /// 查询 GitHub 最新发布：查询跑在后台线程，结果回 UI。
    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            crate::updater::Phase::Checking | crate::updater::Phase::Downloading { .. }
        ) {
            return;
        }
        self.update = crate::updater::Phase::Checking;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { crate::updater::latest_release() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            weak.update(cx, |app, cx| {
                app.update = match result {
                    Ok(Some(info)) => crate::updater::Phase::Available(info),
                    Ok(None) => crate::updater::Phase::UpToDate(env!("CARGO_PKG_VERSION").to_string()),
                    Err(err) => crate::updater::Phase::Failed(err),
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
            crate::updater::Phase::Available(info) => info.clone(),
            _ => return,
        };
        self.update = crate::updater::Phase::Downloading { received: 0, total: None };
        cx.notify();

        let (progress_tx, progress_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let target = crate::updater::temp_exe_path();
        let url = info.download_url.clone();
        let tag = info.tag.clone();
        std::thread::spawn(move || {
            let applied = crate::updater::download(&url, &target, &mut |received, total| {
                let _ = progress_tx.send((received, total));
            })
            .and_then(|()| {
                let size = std::fs::metadata(&target)
                    .map(|meta| meta.len())
                    .unwrap_or(0);
                crate::updater::apply(&target).map(|_| size)
            });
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
                        app.update = crate::updater::Phase::Downloading { received, total };
                        cx.notify();
                    })
                    .ok();
                }
                match done_rx.try_recv() {
                    Ok((tag, applied)) => {
                        weak.update(cx, |app, cx| {
                            app.update = match applied {
                                Ok(size) => crate::updater::Phase::Ready { tag, size },
                                Err(err) => crate::updater::Phase::Failed(err),
                            };
                            cx.notify();
                        })
                        .ok();
                        return;
                    }
                    Err(_) => {}
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
            }
        })
        .detach();
    }

    /// 启动新版本并退出当前进程。
    pub fn restart_now(&mut self) {
        let _ = crate::updater::restart();
    }
}
