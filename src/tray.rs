//! 系统托盘挂载、动态原生右键菜单构建与左右键事件派发。
//!
//! 关键产品约束：
//! - 托盘仅显示纯彩色“球形金色魔晶石”图形图标，不附带任何文字或角标；
//! - 左键单击切换“纯粹上传浮窗”开关（`with_menu_on_left_click(false)`）；
//! - 右键单击触发 `TrayEvent::RightClickPressed` 以在弹窗前立即关闭已打开的上传浮窗，
//!   同时动态刷新物理局域网地址列表与“正在共享 (N) ▸”子菜单。

use std::path::Path;
use std::sync::Arc;

use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::network::list_lan_endpoints;
use crate::state::{AppState, SharedFile, format_bytes};

const MENU_COPY_PREFIX: &str = "copy:";
const MENU_UNSHARE_PREFIX: &str = "unshare:";
const MENU_OPEN_BROWSER: &str = "open_browser";
const MENU_OPEN_SAVE_DIR: &str = "open_save_dir";
const MENU_CLEAR_ALL_SHARED: &str = "clear_all_shared";
const MENU_OPEN_SETTINGS: &str = "open_settings";
const MENU_QUIT_APP: &str = "quit_app";

/// 托盘图标在屏幕上的物理坐标锚区（供左键上传浮窗紧贴托盘定位）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrayAnchorRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<Rect> for TrayAnchorRect {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.position.x,
            y: rect.position.y,
            width: f64::from(rect.size.width),
            height: f64::from(rect.size.height),
        }
    }
}

/// 托盘与原生菜单派发给主 UI 事件循环的高层语义事件。
#[derive(Debug, Clone, PartialEq)]
pub enum TrayUiEvent {
    /// 左键单击托盘图标，附带托盘图标屏幕锚点坐标。
    LeftClick { anchor: TrayAnchorRect },
    /// 右键按下/点击托盘图标：必须先关闭已打开的上传浮窗，并按需重建菜单。
    RightClick,
    /// 用户点击了原生右键菜单项。
    MenuCommand(TrayMenuCommand),
}

/// 解析后的右键菜单命令。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayMenuCommand {
    CopyAddress(String),
    OpenInBrowser,
    OpenSaveDir,
    UnshareFile(String),
    ClearAllShared,
    OpenSettings,
    QuitApp,
}

/// 解析 `muda::MenuId` 字符串为强类型命令。
pub fn parse_menu_command(id: &str) -> Option<TrayMenuCommand> {
    if let Some(url) = id.strip_prefix(MENU_COPY_PREFIX) {
        return Some(TrayMenuCommand::CopyAddress(url.to_owned()));
    }
    if let Some(file_id) = id.strip_prefix(MENU_UNSHARE_PREFIX) {
        return Some(TrayMenuCommand::UnshareFile(file_id.to_owned()));
    }
    match id {
        MENU_OPEN_BROWSER => Some(TrayMenuCommand::OpenInBrowser),
        MENU_OPEN_SAVE_DIR => Some(TrayMenuCommand::OpenSaveDir),
        MENU_CLEAR_ALL_SHARED => Some(TrayMenuCommand::ClearAllShared),
        MENU_OPEN_SETTINGS => Some(TrayMenuCommand::OpenSettings),
        MENU_QUIT_APP => Some(TrayMenuCommand::QuitApp),
        _ => None,
    }
}

/// 将指定文本写入系统剪贴板（按需瞬时创建并立即释放，零常驻内存）。
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|err| format!("无法访问系统剪贴板：{err}"))?;
    clipboard
        .set_text(text.to_owned())
        .map_err(|err| format!("写入系统剪贴板失败：{err}"))
}

/// 使用系统默认应用打开 URL 或本地文件夹（非阻塞）。
pub fn open_target_detached(target: impl AsRef<std::ffi::OsStr>) {
    let _ = open::that_detached(target);
}

/// 在系统默认文件管理器中打开接收目录。
pub fn open_save_directory(dir: &Path) {
    open_target_detached(dir);
}

/// 运行期系统托盘句柄（须驻留在主线程持有直至退出）。
pub struct TrayController {
    tray: TrayIcon,
    state: Arc<AppState>,
}

impl TrayController {
    /// 创建并挂载纯球形金色魔晶石系统托盘图标与初始动态菜单。
    pub fn new(state: Arc<AppState>) -> Result<Self, String> {
        let (rgba, width, height) = crate::icon::tray_icon_rgba();
        let icon = Icon::from_rgba(rgba, width, height)
            .map_err(|err| format!("构建托盘图标失败：{err}"))?;

        let (menu, tooltip) = build_dynamic_menu_and_tooltip(&state);

        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(&tooltip)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|err| format!("创建系统托盘失败：{err}"))?;

        Ok(Self { tray, state })
    }

    /// 刷新动态右键菜单（实时查询最新物理局域网 IP、剔除失效共享文件）与托盘悬停提示。
    pub fn refresh_menu_and_tooltip(&self) {
        let (menu, tooltip) = build_dynamic_menu_and_tooltip(&self.state);
        self.tray.set_menu(Some(Box::new(menu)));
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    /// 查询托盘图标当前屏幕锚区（用于二次启动唤醒时直接定位上传浮窗）。
    pub fn anchor_rect(&self) -> Option<TrayAnchorRect> {
        self.tray.rect().map(TrayAnchorRect::from)
    }
}

/// 注册全局托盘与菜单回调并桥接为异步 `UnboundedReceiver<TrayUiEvent>`。
pub fn install_event_bridge() -> tokio::sync::mpsc::UnboundedReceiver<TrayUiEvent> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();

    let click_tx = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button,
            button_state,
            rect,
            ..
        } = event
        {
            match (button, button_state) {
                (MouseButton::Left, MouseButtonState::Up) => {
                    let _ = click_tx.send(TrayUiEvent::LeftClick {
                        anchor: TrayAnchorRect::from(rect),
                    });
                }
                (MouseButton::Right, MouseButtonState::Down) => {
                    // 在右键按下阶段立即派发，确保上传浮窗在右键菜单弹出前就被关闭销毁
                    let _ = click_tx.send(TrayUiEvent::RightClick);
                }
                _ => {}
            }
        }
    }));

    let menu_tx = tx;
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some(cmd) = parse_menu_command(event.id.as_ref()) {
            let _ = menu_tx.send(TrayUiEvent::MenuCommand(cmd));
        }
    })));

    rx
}

fn build_dynamic_menu_and_tooltip(state: &AppState) -> (Menu, String) {
    let port = state.active_port();
    let endpoints = list_lan_endpoints();
    let shared_files = state.list_shared_files_pruned();

    let tooltip = match endpoints.first() {
        Some(primary) => format!("LanDrop - http://{}:{port}", primary.ip),
        None => format!("LanDrop - http://127.0.0.1:{port}"),
    };

    let menu = Menu::new();

    // 1. 访问地址项（多网卡并列展示，点击即复制完整 http://<IP>:<Port>）
    if endpoints.is_empty() {
        let url = format!("http://127.0.0.1:{port}");
        let item = MenuItem::with_id(
            MenuId::new(format!("{MENU_COPY_PREFIX}{url}")),
            format!("访问地址: 127.0.0.1:{port}（点击复制）"),
            true,
            None,
        );
        let _ = menu.append(&item);
    } else if endpoints.len() == 1 {
        let ep = &endpoints[0];
        let url = format!("http://{}:{port}", ep.ip);
        let item = MenuItem::with_id(
            MenuId::new(format!("{MENU_COPY_PREFIX}{url}")),
            format!("访问地址: {}:{port}（点击复制）", ep.ip),
            true,
            None,
        );
        let _ = menu.append(&item);
    } else {
        let multi_sub = Submenu::new(
            format!(
                "访问地址: {}:{port} 等 {} 项（点击复制）",
                endpoints[0].ip,
                endpoints.len()
            ),
            true,
        );
        for ep in &endpoints {
            let url = format!("http://{}:{port}", ep.ip);
            let label = format!("{}:{port}  [{}]（点击复制）", ep.ip, ep.interface_name);
            let item = MenuItem::with_id(
                MenuId::new(format!("{MENU_COPY_PREFIX}{url}")),
                label,
                true,
                None,
            );
            let _ = multi_sub.append(&item);
        }
        let _ = menu.append(&multi_sub);
    }

    // 2. 在本机浏览器中打开
    let open_browser = MenuItem::with_id(
        MenuId::new(MENU_OPEN_BROWSER),
        "在本机浏览器中打开",
        true,
        None,
    );
    let _ = menu.append(&open_browser);

    // 3. 打开接收文件夹
    let open_folder = MenuItem::with_id(
        MenuId::new(MENU_OPEN_SAVE_DIR),
        "打开接收文件夹",
        true,
        None,
    );
    let _ = menu.append(&open_folder);

    // 4. 动态“正在共享 (N) ▸”子菜单
    let shared_submenu = build_shared_submenu(&shared_files);
    let _ = menu.append(&shared_submenu);

    // 5. 设置与退出
    let _ = menu.append(&PredefinedMenuItem::separator());
    let open_settings = MenuItem::with_id(MenuId::new(MENU_OPEN_SETTINGS), "设置...", true, None);
    let _ = menu.append(&open_settings);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let quit_item = MenuItem::with_id(MenuId::new(MENU_QUIT_APP), "退出", true, None);
    let _ = menu.append(&quit_item);

    (menu, tooltip)
}

fn build_shared_submenu(files: &[SharedFile]) -> Submenu {
    let submenu = Submenu::new(format!("正在共享 ({})", files.len()), true);

    if files.is_empty() {
        let empty = MenuItem::new("暂无共享文件", false, None);
        let _ = submenu.append(&empty);
        return submenu;
    }

    for file in files {
        let label = format!(
            "{} ({})",
            truncate_menu_filename(&file.name, 34),
            format_bytes(file.size)
        );
        let item = MenuItem::with_id(
            MenuId::new(format!("{MENU_UNSHARE_PREFIX}{}", file.id)),
            label,
            true,
            None,
        );
        let _ = submenu.append(&item);
    }

    let _ = submenu.append(&PredefinedMenuItem::separator());
    let clear_all = MenuItem::with_id(
        MenuId::new(MENU_CLEAR_ALL_SHARED),
        "清空全部共享",
        true,
        None,
    );
    let _ = submenu.append(&clear_all);

    submenu
}

/// 截断过长文件名，保留首尾字符与扩展名便于在原生菜单中辨识。
fn truncate_menu_filename(name: &str, max_chars: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max_chars {
        return name.to_owned();
    }
    let keep_head = max_chars.saturating_sub(11).max(6);
    let keep_tail = 8;
    let head: String = chars[..keep_head].iter().collect();
    let tail: String = chars[chars.len().saturating_sub(keep_tail)..]
        .iter()
        .collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_menu_command_ids_accurately() {
        assert_eq!(
            parse_menu_command("copy:http://192.168.31.108:8080"),
            Some(TrayMenuCommand::CopyAddress(
                "http://192.168.31.108:8080".into()
            ))
        );
        assert_eq!(
            parse_menu_command("unshare:abc12345"),
            Some(TrayMenuCommand::UnshareFile("abc12345".into()))
        );
        assert_eq!(
            parse_menu_command("open_browser"),
            Some(TrayMenuCommand::OpenInBrowser)
        );
        assert_eq!(
            parse_menu_command("open_save_dir"),
            Some(TrayMenuCommand::OpenSaveDir)
        );
        assert_eq!(
            parse_menu_command("clear_all_shared"),
            Some(TrayMenuCommand::ClearAllShared)
        );
        assert_eq!(
            parse_menu_command("open_settings"),
            Some(TrayMenuCommand::OpenSettings)
        );
        assert_eq!(
            parse_menu_command("quit_app"),
            Some(TrayMenuCommand::QuitApp)
        );
        assert_eq!(parse_menu_command("unknown"), None);
    }

    #[test]
    fn truncates_long_unicode_filenames_cleanly() {
        assert_eq!(truncate_menu_filename("report.pdf", 34), "report.pdf");
        let long = "2026年度跨部门架构评审最终归档演示录像高清母带版本.mp4";
        let truncated = truncate_menu_filename(long, 20);
        assert!(truncated.contains('…'));
        assert!(truncated.ends_with(".mp4"));
    }
}
