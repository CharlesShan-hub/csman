//! GUI 入口薄壳：窗口、资源与业务实现都在库里（见 `src/lib.rs`）。

// release 构建为 GUI 子系统：终端里敲 csman 不阻塞、双击不闪控制台黑窗；
// debug 保留控制台，方便看日志和 panic 输出。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    csman::run();
}
