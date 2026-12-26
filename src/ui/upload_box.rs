//! 左键「纯粹上传浮窗」视图状态与渲染（328×228 逻辑像素、固定锚定、不可拖动、置顶常驻）。
//!
//! 需求变更：移除底部常驻的“当前共共享 N 个文件”提示栏，默认仅呈现极简纯粹的拖拽与点击上传区；
//! 仅在刚添加文件成功或拖入文件夹被拦截时短暂展示单行瞬态结果反馈（不含总共享计数）。

use std::time::{Duration, Instant};

use iced::widget::{Column, Space, button, column, container, row, svg, text};
use iced::{Alignment, Element, Length, Padding};

use crate::icon::LOGO_SVG;
use crate::state::AddFilesResult;
use crate::ui::theme::{self, StatusTone};

pub const UPLOAD_BOX_WIDTH: f32 = 328.0;
pub const UPLOAD_BOX_HEIGHT: f32 = 228.0;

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
#[derive(Debug, Clone, Default)]
pub struct UploadBoxState {
    pub is_drag_hover: bool,
    pub feedback: Option<(String, StatusTone)>,
    // 聚合同一批多文件拖拽事件（winit OLE 模式会逐文件连续触发 FileDropped）
    last_drop_at: Option<Instant>,
    batch_added: usize,
    batch_duplicates: usize,
    batch_skipped_dirs: usize,
}

impl UploadBoxState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 合并单次拖拽或文件对话框批量添加的结果，仅展示精简的操作反馈（不展示总共享数量）。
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
            self.feedback = Some(("暂不支持文件夹，请压缩后拖入".to_owned(), StatusTone::Error));
        } else if self.batch_added > 0 {
            let mut msg = format!("✓ 已加入共享 {} 个文件", self.batch_added);
            if self.batch_skipped_dirs > 0 {
                msg.push_str("，已跳过文件夹");
            }
            self.feedback = Some((msg, StatusTone::Success));
        } else if self.batch_duplicates > 0 {
            self.feedback = Some(("所选文件已在共享列表中".to_owned(), StatusTone::Neutral));
        } else {
            self.feedback = None;
        }
    }

    /// 清除瞬态提示，回归纯粹上传框界面。
    pub fn clear_feedback(&mut self) {
        self.last_drop_at = None;
        self.feedback = None;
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

        let mut body = column![dropzone]
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 2.0,
                right: 14.0,
                bottom: 14.0,
                left: 14.0,
            });

        if let Some((msg, tone)) = &self.feedback {
            let feedback_pill = container(text(msg).size(12).wrapping(text::Wrapping::None))
                .width(Length::Fill)
                .height(Length::Fixed(28.0))
                .padding(Padding::from([0.0, 11.0]))
                .align_y(Alignment::Center)
                .style(theme::status_pill(*tone));
            body = body.push(feedback_pill);
        }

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
