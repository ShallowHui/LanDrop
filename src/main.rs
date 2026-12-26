#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 各阶段模块将在此逐步串联启动：
    // 1. 平台初始化（macOS Accessory 模式）
    // 2. 单实例检测与二次启动唤醒
    // 3. 后台 Tokio 异步 Web 服务
    // 4. 系统托盘、动态菜单与按需毛玻璃 Iced Daemon UI
    let _ = std::any::type_name::<lan_drop::config::AppConfig>();
}
