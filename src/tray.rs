//! 系统托盘挂载、悬停提示刷新与左右键事件派发。
//!
//! 关键产品约束与 Bug 修复说明：
//! - 托盘仅显示纯彩色“球形金色魔晶石”图形图标，不附带任何文字或角标；
//! - 不再挂载 Win32 原生 `HMENU`（`muda`），彻底避免两点问题：
//!   1. Windows 原生 `HMENU` 为传统灰白直角样式，与产品浅色毛玻璃视觉风格严重割裂；
//!   2. `tray-icon` 在右键松开时同步进入 `TrackPopupMenu` 模态消息循环会阻塞主线程，
//!      导致已打开的上传浮窗无法在右键菜单弹出前关闭销毁。
//! - 改由主线程 `LanDropDaemon` 响应左右键事件，右键时立即销毁上传浮窗并按需弹出自绘浅色毛玻璃菜单。

use std::path::Path;
use std::sync::Arc;

use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::network::{LanEndpoint, list_lan_endpoints};
use crate::state::AppState;

/// 托盘图标在屏幕上的物理坐标锚区（供上传浮窗与毛玻璃右键菜单紧贴托盘定位）。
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

/// 托盘派发给主 UI 事件循环的高层语义事件。
#[derive(Debug, Clone, PartialEq)]
pub enum TrayUiEvent {
    /// 左键单击托盘图标，附带托盘图标屏幕锚点坐标。
    LeftClick { anchor: TrayAnchorRect },
    /// 右键单击托盘图标，附带托盘图标屏幕锚点坐标（须先关闭已打开的上传浮窗再切换毛玻璃菜单）。
    RightClick { anchor: TrayAnchorRect },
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
    /// 创建并挂载纯球形金色魔晶石系统托盘图标（不绑定阻塞式原生右键菜单）。
    pub fn new(state: Arc<AppState>) -> Result<Self, String> {
        let (rgba, width, height) = crate::icon::tray_icon_rgba();
        let icon = Icon::from_rgba(rgba, width, height)
            .map_err(|err| format!("构建托盘图标失败：{err}"))?;

        let tooltip = build_tooltip(&state);

        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(&tooltip)
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(false)
            .build()
            .map_err(|err| format!("创建系统托盘失败：{err}"))?;

        Ok(Self { tray, state })
    }

    /// 刷新托盘悬停提示（实时反映最新物理局域网 IP 与端口）。
    pub fn refresh_tooltip(&self) {
        let endpoints = list_lan_endpoints();
        self.refresh_tooltip_with_endpoints(&endpoints);
    }

    /// 复用已采集的网卡端点刷新托盘悬停提示，避免右键菜单弹出前重复枚举系统网卡造成多余阻塞延迟。
    pub fn refresh_tooltip_with_endpoints(&self, endpoints: &[LanEndpoint]) {
        let tooltip = build_tooltip_with_endpoints(&self.state, endpoints);
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    /// 查询托盘图标当前屏幕锚区（用于二次启动唤醒或动态重锚定）。
    pub fn anchor_rect(&self) -> Option<TrayAnchorRect> {
        self.tray.rect().map(TrayAnchorRect::from)
    }
}

/// 注册全局托盘点击回调并桥接为异步 `UnboundedReceiver<TrayUiEvent>`。
pub fn install_event_bridge() -> tokio::sync::mpsc::UnboundedReceiver<TrayUiEvent> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();

    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } = event
        {
            let anchor = TrayAnchorRect::from(rect);
            match button {
                MouseButton::Left => {
                    let _ = tx.send(TrayUiEvent::LeftClick { anchor });
                }
                MouseButton::Right => {
                    let _ = tx.send(TrayUiEvent::RightClick { anchor });
                }
                _ => {}
            }
        }
    }));

    rx
}

fn build_tooltip(state: &AppState) -> String {
    let endpoints = list_lan_endpoints();
    build_tooltip_with_endpoints(state, &endpoints)
}

fn build_tooltip_with_endpoints(state: &AppState, endpoints: &[LanEndpoint]) -> String {
    let port = state.active_port();
    match endpoints.first() {
        Some(primary) => format!("LanDrop - http://{}:{port}", primary.ip),
        None => format!("LanDrop - http://127.0.0.1:{port}"),
    }
}
