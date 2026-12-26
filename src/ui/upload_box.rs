//! 左键「纯粹上传浮窗」视图状态与渲染（328×256 逻辑像素、固定锚定、不可拖动、置顶常驻）。

use std::time::{Duration, Instant};

use iced::widget::{Column, Space, button, column, container, row, svg, text};
use iced::{Alignment, Element, Length, Padding};

use crate::icon::LOGO_SVG;
use crate::state::AddFilesResult;
use crate::ui::theme::{self, StatusTone};

pub const UPLOAD_BOX_WIDTH: f32 = 328.0;
pub const UPLOAD_BOX_HEIGHT: f32 = 256.0;

const UPLOAD_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#0B57D0" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V4"/><path d="m7 9 5-5 5 5"/><path d="M20 16.5v1.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-1.5"/></svg>"##;
const UPLOAD_ICON_ACTIVE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V4"/><path d="m7 9 5-5 5 5"/><path d="M20 16.5v1.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-1.5"/></svg>"##;
const CLOSE_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#475263" stroke-width="2.1" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>"##;

/// 上传浮窗对外交互消息。
#[derive(Debug, Clone)]
pub enum UploadBoxMessage {
    CloseClicked,
    DropzoneClicked,
}

/// 纯粹上传浮窗瞬态 UI 状态（随窗口关闭一并释放）。
#[derive(Debug, Clone)]
pub struct UploadBoxState {
    pub is_drag_hover: bool,
    pub status_text: String,
    pub status_tone: StatusTone,
    // 聚合同一批多文件拖拽事件（winit 会逐文件连续触发 FileDropped）
    last_drop_at: Option<Instant>,
    batch_added: usize,
    batch_duplicates: usize,
    batch_skipped_dirs: usize,
}

impl UploadBoxState {
    pub fn new(current_shared_count: usize) -> Self {
        let status_text = if current_shared_count > 0 {
            format!("当前共共享 {current_shared_count} 个文件")
        } else {
            "支持单文件或多文件批量共享".to_owned()
        };
        Self {
            is_drag_hover: false,
            status_text,
            status_tone: StatusTone::Neutral,
            last_drop_at: None,
            batch_added: 0,
            batch_duplicates: 0,
            batch_skipped_dirs: 0,
        }
    }

    /// 合并单次拖拽或文件对话框批量添加的结果，并刷新底部状态胶囊提示。
    pub fn record_add_result(&mut self, res: &AddFilesResult, from_drag_drop: bool) {
        let now = Instant::now();
        let within_batch = from_drag_drop
            && self
                .last_drop_at
                .is_some_and(|prev| now.duration_since(prev) <= Duration::from_millis(250));

        if within_batch {
            self.batch_added += res.added;
            self.batch_duplicates += res.duplicates;
            self.batch_skipped_dirs += res.skipped_dirs;
        } else {
            self.batch_added = res.added;
            self.batch_duplicates = res.duplicates;
            self.batch_skipped_dirs = res.skipped_dirs;
        }
        self.last_drop_at = if from_drag_drop { Some(now) } else { None };

        if self.batch_skipped_dirs > 0 && self.batch_added == 0 {
            self.status_text = "暂不支持文件夹，请压缩后拖入".to_owned();
            self.status_tone = StatusTone::Error;
        } else if self.batch_added > 0 {
            let mut msg = format!(
                "✓ 已加入共享 {} 个文件（共 {} 个）",
                self.batch_added, res.total_shared
            );
            if self.batch_skipped_dirs > 0 {
                msg.push_str("，已跳过文件夹");
            }
            self.status_text = msg;
            self.status_tone = StatusTone::Success;
        } else if self.batch_duplicates > 0 {
            self.status_text = format!("所选文件已在共享列表中（共 {} 个）", res.total_shared);
            self.status_tone = StatusTone::Neutral;
        } else {
            self.status_text = format!("当前共共享 {} 个文件", res.total_shared);
            self.status_tone = StatusTone::Neutral;
        }
    }

    /// 当右键菜单取消单个共享或清空全部共享时同步更新当前共享数量提示。
    pub fn sync_shared_count(&mut self, total_shared: usize) {
        self.last_drop_at = None;
        if total_shared == 0 {
            self.status_text = "当前暂无共享文件".to_owned();
        } else {
            self.status_text = format!("当前共共享 {total_shared} 个文件");
        }
        self.status_tone = StatusTone::Neutral;
    }

    pub fn view(&self) -> Element<'_, UploadBoxMessage> {
        let logo = svg(svg::Handle::from_memory(LOGO_SVG.as_bytes()))
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0));

        let close_icon = svg(svg::Handle::from_memory(CLOSE_ICON_SVG.as_bytes()))
            .width(Length::Fixed(15.0))
            .height(Length::Fixed(15.0));

        let close_btn = button(
            container(close_icon)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(theme::icon_close_button)
        .on_press(UploadBoxMessage::CloseClicked);

        let header = row![
            logo,
            text("共享文件").size(14).color(theme::ON_SURFACE),
            Space::new().width(Length::Fill),
            close_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 10.0,
            right: 10.0,
            bottom: 6.0,
            left: 16.0,
        });

        let emblem_svg = if self.is_drag_hover {
            UPLOAD_ICON_ACTIVE_SVG
        } else {
            UPLOAD_ICON_SVG
        };
        let emblem = container(
            svg(svg::Handle::from_memory(emblem_svg.as_bytes()))
                .width(Length::Fixed(23.0))
                .height(Length::Fixed(23.0)),
        )
        .width(Length::Fixed(46.0))
        .height(Length::Fixed(46.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::emblem_box(self.is_drag_hover));

        let primary_label = if self.is_drag_hover {
            "松开鼠标立即加入共享"
        } else {
            "拖拽文件到此处对外共享"
        };

        let hint_row = row![
            text("或 ").size(12).color(theme::ON_SURFACE_VARIANT),
            text("点击选择文件").size(12).color(theme::PRIMARY),
            text("（支持多选）")
                .size(12)
                .color(theme::ON_SURFACE_VARIANT),
        ]
        .align_y(Alignment::Center);

        let dropzone_content: Column<'_, UploadBoxMessage> = column![
            emblem,
            text(primary_label).size(13.5).color(theme::ON_SURFACE),
            hint_row,
        ]
        .spacing(7)
        .align_x(Alignment::Center);

        let dropzone = button(
            container(dropzone_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(12)
        .style(theme::dropzone_button(self.is_drag_hover))
        .on_press(UploadBoxMessage::DropzoneClicked);

        let status_bar = container(
            text(&self.status_text)
                .size(12)
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fill)
        .height(Length::Fixed(30.0))
        .padding(Padding::from([0.0, 11.0]))
        .align_y(Alignment::Center)
        .style(theme::status_pill(self.status_tone));

        let body = column![dropzone, status_bar]
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 2.0,
                right: 14.0,
                bottom: 14.0,
                left: 14.0,
            });

        container(
            column![header, body]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::flyout_shell)
        .into()
    }
}
