#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use lan_drop::config::AppConfig;
use lan_drop::single_instance::{self, AcquireOutcome};
use lan_drop::state::{AppState, cleanup_part_files};
use lan_drop::tray::{self, TrayController};
use lan_drop::ui::{self, RuntimeBootstrap};

fn main() {
    // 1. macOS 提前切换至 Accessory 策略，彻底避免出现在 Dock 栏与 Cmd+Tab 切换器
    configure_platform_runtime();

    // 2. 单实例进程锁：若已有实例运行则唤醒对方上传浮窗后立即退出
    let (single_instance, wake_rx) = match single_instance::acquire_default() {
        Ok(AcquireOutcome::Primary { guard, wake_rx }) => (guard, wake_rx),
        Ok(AcquireOutcome::AlreadyRunning { .. }) => return,
        Err(err) => {
            eprintln!("初始化单实例保护失败：{err}");
            return;
        }
    };

    // 3. 加载配置并清理上次异常退出可能残留的 .landrop-*.part 临时接收文件
    let config = AppConfig::load_or_default();
    let _ = cleanup_part_files(&config.save_dir);

    // 4. 初始化共享状态机与通知桥接通道
    let app_state = Arc::new(AppState::new(config));
    let (received_tx, received_rx) = tokio::sync::mpsc::unbounded_channel();
    app_state.set_received_notifier(received_tx);

    // 5. 注册系统托盘与原生菜单事件桥接，并在主线程挂载纯球形金色魔晶石托盘图标
    let tray_rx = tray::install_event_bridge();
    let tray = match TrayController::new(Arc::clone(&app_state)) {
        Ok(ctrl) => ctrl,
        Err(err) => {
            eprintln!("挂载系统托盘失败：{err}");
            return;
        }
    };

    // 6. 进入按需毛玻璃桌面守护模式（启动阶段 0 窗口分配，空闲内存 5~10 MB）
    let bootstrap = RuntimeBootstrap {
        app_state,
        tray,
        tray_rx,
        wake_rx,
        received_rx,
        single_instance,
    };

    if let Err(err) = ui::run_daemon(bootstrap) {
        eprintln!("运行桌面守护进程失败：{err}");
    }
}

#[cfg(target_os = "macos")]
fn configure_platform_runtime() {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::MainThreadMarker;

    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}

#[cfg(not(target_os = "macos"))]
fn configure_platform_runtime() {}
