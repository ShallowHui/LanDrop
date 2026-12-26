//! 托盘右键「浅色毛玻璃自定义菜单」视图与状态（替换 Windows 原生 `HMENU` 样式）。
//!
//! 按需创建、关闭即销毁释放内存，视觉风格与已验证交互原型保持一致：
//! - 通透浅色毛玻璃背景（Windows 11 浅色 Acrylic + 硬件圆角与原生外阴影 / macOS Vibrancy）；
//! - 清晰单色线条图标、等宽蓝色 `IP:Port` 访问地址一键复制、多物理网卡切换；
//! - 内嵌“正在共享 (N) ▸”子视图支持逐项点击取消共享与底部红色“清空全部共享”。

use iced::widget::{Column, Space, button, column, container, row, scrollable, svg, text};
use iced::{Alignment, Element, Length, Padding};

use crate::network::LanEndpoint;
use crate::state::{SharedFile, format_bytes};
use crate::ui::theme;

pub const TRAY_MENU_WIDTH: f32 = 264.0;

const ICON_COPY_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#0B57D0" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"##;
const ICON_GLOBE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#475263" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>"##;
const ICON_FOLDER_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#475263" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>"##;
const ICON_SHARE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#475263" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/></svg>"##;
const ICON_SETTINGS_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#475263" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"##;
const ICON_POWER_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#BA1A1A" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>"##;
const ICON_CHEVRON_RIGHT_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#687385" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
const ICON_CHEVRON_LEFT_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#0B57D0" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6"/></svg>"##;
const ICON_TRASH_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#BA1A1A" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/></svg>"##;

/// 毛玻璃托盘右键菜单当前展示的子页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPage {
    Main,
    Addresses,
    SharedFiles,
}

/// 托盘右键菜单交互消息。
#[derive(Debug, Clone)]
pub enum TrayMenuMessage {
    CopyAddress(String),
    OpenAddressesPage,
    OpenSharedPage,
    BackToMain,
    OpenInBrowser,
    OpenSaveDir,
    UnshareFile(String),
    ClearAllShared,
    OpenSettings,
    QuitApp,
}

/// 托盘右键毛玻璃菜单瞬态数据快照（随菜单关闭立即释放）。
#[derive(Debug, Clone)]
pub struct TrayMenuState {
    pub page: MenuPage,
    pub port: u16,
    pub endpoints: Vec<LanEndpoint>,
    pub shared_files: Vec<SharedFile>,
}

impl TrayMenuState {
    pub fn new(port: u16, endpoints: Vec<LanEndpoint>, shared_files: Vec<SharedFile>) -> Self {
        Self {
            page: MenuPage::Main,
            port,
            endpoints,
            shared_files,
        }
    }

    /// 按当前页面与列表条目动态计算紧贴内容的逻辑窗口高度，避免多余留白。
    pub fn preferred_height(&self) -> f32 {
        match self.page {
            MenuPage::Main => 266.0,
            MenuPage::Addresses => {
                let rows = self.endpoints.len().clamp(1, 5) as f32;
                (56.0 + rows * 44.0 + 14.0).clamp(116.0, 290.0)
            }
            MenuPage::SharedFiles => {
                if self.shared_files.is_empty() {
                    118.0
                } else {
                    let rows = self.shared_files.len().clamp(1, 6) as f32;
                    let list_h = (rows * 34.0 + (rows - 1.0) * 2.0).min(216.0);
                    // 顶栏(34) + 分隔线(9) + 提示(22) + 列表 + 分隔线(9) + 清空按钮(34) + 内边距与间距(24)
                    (132.0 + list_h).min(348.0)
                }
            }
        }
    }

    pub fn view(&self) -> Element<'_, TrayMenuMessage> {
        let content: Element<'_, TrayMenuMessage> = match self.page {
            MenuPage::Main => self.view_main(),
            MenuPage::Addresses => self.view_addresses(),
            MenuPage::SharedFiles => self.view_shared_files(),
        };

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(6)
            .style(theme::tray_menu_shell)
            .into()
    }

    fn view_main(&self) -> Element<'_, TrayMenuMessage> {
        let address_btn = if self.endpoints.len() <= 1 {
            let ip_str = self
                .endpoints
                .first()
                .map(|e| e.ip.to_string())
                .unwrap_or_else(|| "127.0.0.1".to_owned());
            let endpoint_label = format!("{ip_str}:{}", self.port);
            let url = format!("http://{endpoint_label}");

            button(
                row![
                    menu_icon(ICON_COPY_SVG),
                    column![
                        text(endpoint_label)
                            .size(12.5)
                            .color(theme::PRIMARY)
                            .wrapping(text::Wrapping::None),
                        text("点击复制访问地址")
                            .size(11)
                            .color(theme::MUTED)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(48.0))
            .padding(Padding::from([6.0, 10.0]))
            .style(theme::menu_item_button)
            .on_press(TrayMenuMessage::CopyAddress(url))
        } else {
            let primary = self.endpoints[0].ip;
            let count = self.endpoints.len();
            button(
                row![
                    menu_icon(ICON_COPY_SVG),
                    column![
                        text(format!("{primary}:{}", self.port))
                            .size(12.5)
                            .color(theme::PRIMARY)
                            .wrapping(text::Wrapping::None),
                        text(format!("共 {count} 个网卡地址，点击选择"))
                            .size(11)
                            .color(theme::MUTED)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                    chevron_right_icon(),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(48.0))
            .padding(Padding::from([6.0, 10.0]))
            .style(theme::menu_item_button)
            .on_press(TrayMenuMessage::OpenAddressesPage)
        };

        let open_browser = action_row(
            ICON_GLOBE_SVG,
            "在本机浏览器中打开",
            TrayMenuMessage::OpenInBrowser,
        );
        let open_folder = action_row(
            ICON_FOLDER_SVG,
            "打开接收文件夹",
            TrayMenuMessage::OpenSaveDir,
        );

        let shared_btn = button(
            row![
                menu_icon(ICON_SHARE_SVG),
                text(format!("正在共享 ({})", self.shared_files.len()))
                    .size(13)
                    .color(theme::ON_SURFACE),
                Space::new().width(Length::Fill),
                chevron_right_icon(),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding(Padding::from([6.0, 10.0]))
        .style(theme::menu_item_button)
        .on_press(TrayMenuMessage::OpenSharedPage);

        let settings_btn = action_row(ICON_SETTINGS_SVG, "设置...", TrayMenuMessage::OpenSettings);

        let quit_btn = button(
            row![
                menu_icon(ICON_POWER_SVG),
                text("退出").size(13).color(theme::ERROR),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding(Padding::from([6.0, 10.0]))
        .style(theme::menu_danger_button)
        .on_press(TrayMenuMessage::QuitApp);

        column![
            address_btn,
            open_browser,
            open_folder,
            shared_btn,
            divider(),
            settings_btn,
            divider(),
            quit_btn,
        ]
        .spacing(2)
        .width(Length::Fill)
        .into()
    }

    fn view_addresses(&self) -> Element<'_, TrayMenuMessage> {
        let header = back_header("选择局域网访问地址");

        let mut list = Column::new().spacing(2).width(Length::Fill);
        for ep in &self.endpoints {
            let endpoint_str = format!("{}:{}", ep.ip, self.port);
            let url = format!("http://{endpoint_str}");
            let item = button(
                column![
                    text(endpoint_str)
                        .size(12.5)
                        .color(theme::PRIMARY)
                        .wrapping(text::Wrapping::None),
                    text(&ep.interface_name)
                        .size(11)
                        .color(theme::MUTED)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(1)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fixed(42.0))
            .padding(Padding::from([5.0, 10.0]))
            .style(theme::menu_item_button)
            .on_press(TrayMenuMessage::CopyAddress(url));
            list = list.push(item);
        }

        column![
            header,
            divider(),
            scrollable(list)
                .style(theme::subtle_scrollable)
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(2)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_shared_files(&self) -> Element<'_, TrayMenuMessage> {
        let header = back_header(&format!("正在共享 ({})", self.shared_files.len()));

        if self.shared_files.is_empty() {
            let empty = container(text("暂无共享文件").size(12.5).color(theme::MUTED))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center);
            return column![header, divider(), empty]
                .spacing(2)
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }

        let hint = container(
            text("点击任意文件即可取消共享")
                .size(11)
                .color(theme::MUTED),
        )
        .padding(Padding::from([3.0, 10.0]))
        .width(Length::Fill);

        let mut list = Column::new().spacing(2).width(Length::Fill);
        for file in &self.shared_files {
            let name_display = truncate_menu_filename(&file.name, 20);
            let size_display = format_bytes(file.size);
            let item = button(
                row![
                    text(name_display)
                        .size(12.5)
                        .color(theme::ON_SURFACE)
                        .wrapping(text::Wrapping::None)
                        .width(Length::Fill),
                    text(size_display)
                        .size(11)
                        .color(theme::MUTED)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
            .padding(Padding::from([6.0, 10.0]))
            .style(theme::menu_item_button)
            .on_press(TrayMenuMessage::UnshareFile(file.id.clone()));
            list = list.push(item);
        }

        let clear_btn = button(
            row![
                menu_icon(ICON_TRASH_SVG),
                text("清空全部共享").size(13).color(theme::ERROR),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding(Padding::from([6.0, 10.0]))
        .style(theme::menu_danger_button)
        .on_press(TrayMenuMessage::ClearAllShared);

        column![
            header,
            divider(),
            hint,
            scrollable(list)
                .style(theme::subtle_scrollable)
                .width(Length::Fill)
                .height(Length::Fill),
            divider(),
            clear_btn,
        ]
        .spacing(2)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn action_row<'a>(
    icon_svg: &'static str,
    label: &'static str,
    msg: TrayMenuMessage,
) -> Element<'a, TrayMenuMessage> {
    button(
        row![
            menu_icon(icon_svg),
            text(label).size(13).color(theme::ON_SURFACE),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(34.0))
    .padding(Padding::from([6.0, 10.0]))
    .style(theme::menu_item_button)
    .on_press(msg)
    .into()
}

fn back_header<'a>(title: &str) -> Element<'a, TrayMenuMessage> {
    button(
        row![
            svg(svg::Handle::from_memory(ICON_CHEVRON_LEFT_SVG.as_bytes()))
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0)),
            text("返回").size(12.5).color(theme::PRIMARY),
            Space::new().width(Length::Fill),
            text(title.to_owned())
                .size(12)
                .color(theme::ON_SURFACE_VARIANT),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(34.0))
    .padding(Padding::from([6.0, 10.0]))
    .style(theme::menu_item_button)
    .on_press(TrayMenuMessage::BackToMain)
    .into()
}

fn menu_icon<'a>(svg_data: &'static str) -> Element<'a, TrayMenuMessage> {
    svg(svg::Handle::from_memory(svg_data.as_bytes()))
        .width(Length::Fixed(15.0))
        .height(Length::Fixed(15.0))
        .into()
}

fn chevron_right_icon<'a>() -> Element<'a, TrayMenuMessage> {
    svg(svg::Handle::from_memory(ICON_CHEVRON_RIGHT_SVG.as_bytes()))
        .width(Length::Fixed(13.0))
        .height(Length::Fixed(13.0))
        .into()
}

fn divider<'a>() -> Element<'a, TrayMenuMessage> {
    container(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(theme::menu_divider),
    )
    .padding(Padding::from([4.0, 6.0]))
    .width(Length::Fill)
    .into()
}

/// 截断过长文件名，保留首尾字符与扩展名便于在菜单中辨识。
pub fn truncate_menu_filename(name: &str, max_chars: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max_chars {
        return name.to_owned();
    }
    let keep_head = max_chars.saturating_sub(9).max(5);
    let keep_tail = 7;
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
    fn truncates_long_unicode_filenames_cleanly() {
        assert_eq!(truncate_menu_filename("report.pdf", 20), "report.pdf");
        let long = "2026年度跨部门架构评审最终归档演示录像高清母带版本.mp4";
        let truncated = truncate_menu_filename(long, 18);
        assert!(truncated.contains('…'));
        assert!(truncated.ends_with(".mp4"));
    }
}
