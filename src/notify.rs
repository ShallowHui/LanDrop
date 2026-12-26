//! 跨平台操作系统原生桌面通知与点击直达接收目录。
//!
//! 统一绑定正式安装包应用标识 `com.landrop.app`：
//! - Windows：通过 WinRT Toast 发送原生通知，注册 `on_activated` 回调以点击直达接收文件夹；
//! - macOS：通过系统原生通知中心推送接收摘要（附带保存目录名提示）。

use std::path::Path;

use crate::state::format_bytes;

/// 与 `Packager.toml` / `Info.plist` / NSIS 快捷方式一致的应用唯一标识。
pub const APP_IDENTIFIER: &str = "com.landrop.app";

/// 发送访客文件接收完成通知（仅当用户开启通知开关时调用）。
pub fn notify_file_received(saved_name: &str, size: u64, save_dir: &Path) {
    let title = "LanDrop · 已收到新文件";
    let body =
        format_received_notification_body(saved_name, size, save_dir, cfg!(target_os = "windows"));
    send_notification(title, &body, Some(save_dir));
}

/// 按平台能力组装通知正文：Windows 支持点击直达文件夹，macOS `osascript` 无点击回调则直接展示保存目录名。
fn format_received_notification_body(
    saved_name: &str,
    size: u64,
    save_dir: &Path,
    supports_click_open: bool,
) -> String {
    let size_text = format_bytes(size);
    if supports_click_open {
        format!("{saved_name} ({size_text}) — 点击打开接收文件夹")
    } else {
        let dir_label = save_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| save_dir.display().to_string());
        format!("{saved_name} ({size_text}) — 已保存至 {dir_label}")
    }
}

/// 启动阶段端口冲突自动顺延至临时端口时，弹出系统通知提示用户。
pub fn notify_port_fallback(preferred_port: u16, actual_port: u16) {
    let title = "LanDrop · 端口已自动调整";
    let body = format!(
        "配置的端口 {preferred_port} 已被占用，当前临时使用端口 {actual_port}（可在设置中修改）"
    );
    send_notification(title, &body, None);
}

#[cfg(target_os = "windows")]
fn send_notification(title: &str, body: &str, open_dir_on_click: Option<&Path>) {
    use tauri_winrt_notification::{Duration, Toast};

    // Bug 修复：将 WinRT 通知调用移出主 UI 线程，既避免阻塞事件循环，
    // 也防止 WinRT 初始化影响主线程 OLE STA 套间从而干扰上传浮窗拖拽。
    let title = title.to_owned();
    let body = body.to_owned();
    let target_dir = open_dir_on_click.map(Path::to_path_buf);
    let _ = std::thread::Builder::new()
        .name("landrop-notify".into())
        .spawn(move || {
            let mut toast = Toast::new(APP_IDENTIFIER)
                .title(&title)
                .text1(&body)
                .duration(Duration::Short);

            if let Some(dir) = target_dir {
                toast = toast.on_activated(move |_action| {
                    let _ = open::that_detached(&dir);
                    Ok(())
                });
            }

            let _ = toast.show();
        });
}

#[cfg(target_os = "macos")]
fn send_notification(title: &str, body: &str, _open_dir_on_click: Option<&Path>) {
    let escaped_title = escape_applescript_string(title);
    let escaped_body = escape_applescript_string(body);
    let script = format!("display notification \"{escaped_body}\" with title \"{escaped_title}\"");
    let _ = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .spawn();
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn send_notification(_title: &str, _body: &str, _open_dir_on_click: Option<&Path>) {}

#[cfg(any(target_os = "macos", test))]
fn escape_applescript_string(raw: &str) -> String {
    // Bug 修复：除反斜杠与双引号外，同步清洗换行符防止异常文件名截断 AppleScript 字符串字面量。
    raw.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_applescript_quotes_backslashes_and_newlines() {
        assert_eq!(
            escape_applescript_string("hello \"world\" \\ path\nline2\r"),
            r#"hello \"world\" \\ path line2 "#
        );
    }

    #[test]
    fn formats_received_body_accurately_per_platform_capability() {
        let dir = Path::new("/Users/demo/Downloads");
        let win_body = format_received_notification_body("demo.pdf", 2048, dir, true);
        assert!(win_body.contains("点击打开接收文件夹"));

        let mac_body = format_received_notification_body("demo.pdf", 2048, dir, false);
        assert!(mac_body.contains("已保存至 Downloads"));
        assert!(!mac_body.contains("点击打开"));
    }
}
