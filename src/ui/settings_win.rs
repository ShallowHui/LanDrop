//! 右键「统一配置小窗」表单状态、5 项配置校验与浅色毛玻璃分组卡片视图。

use std::path::PathBuf;

use iced::widget::{Space, button, column, container, row, scrollable, text, text_input, toggler};
use iced::{Alignment, Element, Length, Padding};

use crate::config::{AppConfig, MIN_PORT};
use crate::ui::theme;

pub const SETTINGS_WIN_WIDTH: f32 = 452.0;
pub const SETTINGS_WIN_HEIGHT: f32 = 564.0;

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeUnit {
    Mb,
    Gb,
}

/// 统一配置小窗交互消息。
#[derive(Debug, Clone)]
pub enum SettingsMessage {
    BrowseSaveDir,
    ToggleUnlimited(bool),
    MaxSizeChanged(String),
    SizeUnitSelected(SizeUnit),
    PortChanged(String),
    ToggleNotify(bool),
    ToggleAuth(bool),
    PasswordChanged(String),
    TogglePasswordVisible,
    Cancel,
    Save,
}

/// 通过表单校验后的配置变更结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSettings {
    pub config: AppConfig,
    /// 仅当目标监听端口相对当前运行端口确实需要切换时为 `true`。
    pub should_restart_port: bool,
}

/// 统一配置小窗编辑表单状态（关闭即销毁）。
#[derive(Debug, Clone)]
pub struct SettingsFormState {
    pub save_dir: PathBuf,
    pub unlimited_size: bool,
    pub max_size_input: String,
    pub size_unit: SizeUnit,
    /// 配置文件中持久化的期望端口（用于识别启动冲突顺延态并避免误覆写）。
    pub configured_port: u16,
    /// 当前后台 Web 服务实际监听的端口。
    pub active_port: u16,
    /// 用户是否手动修改过端口输入框。
    pub port_edited: bool,
    pub port_input: String,
    pub notify_on_receive: bool,
    pub auth_enabled: bool,
    pub password_input: String,
    pub show_password: bool,
    pub saving: bool,

    pub save_dir_error: Option<String>,
    pub max_size_error: Option<String>,
    pub port_error: Option<String>,
    pub auth_error: Option<String>,
    pub general_error: Option<String>,
}

impl SettingsFormState {
    pub fn from_config(cfg: &AppConfig, active_port: u16) -> Self {
        let (unlimited_size, max_size_input, size_unit) = match cfg.max_upload_bytes {
            None => (true, "2".to_owned(), SizeUnit::Gb),
            Some(bytes) if bytes >= GB && bytes.is_multiple_of(GB) => {
                (false, (bytes / GB).to_string(), SizeUnit::Gb)
            }
            Some(bytes) => {
                let mb = bytes.div_ceil(MB).max(1);
                (false, mb.to_string(), SizeUnit::Mb)
            }
        };

        Self {
            save_dir: cfg.save_dir.clone(),
            unlimited_size,
            max_size_input,
            size_unit,
            configured_port: cfg.port,
            active_port,
            port_edited: false,
            port_input: active_port.to_string(),
            notify_on_receive: cfg.notify_on_receive,
            auth_enabled: cfg.auth_enabled,
            password_input: cfg.password.clone(),
            show_password: false,
            saving: false,
            save_dir_error: None,
            max_size_error: None,
            port_error: None,
            auth_error: None,
            general_error: None,
        }
    }

    pub fn clear_errors(&mut self) {
        self.save_dir_error = None;
        self.max_size_error = None;
        self.port_error = None;
        self.auth_error = None;
        self.general_error = None;
    }

    /// 校验全部 5 项输入并构造待应用的 `ValidatedSettings`；若存在字段校验失败则返回 `None` 并在对应字段写入错误文案。
    pub fn validate_and_build(&mut self) -> Option<ValidatedSettings> {
        self.clear_errors();
        let mut has_error = false;

        if let Err(err) = crate::config::check_dir_writable(&self.save_dir) {
            self.save_dir_error = Some(err.to_string());
            has_error = true;
        }

        let max_upload_bytes = if self.unlimited_size {
            None
        } else {
            let trimmed = self.max_size_input.trim();
            match trimmed.parse::<f64>() {
                Ok(v) if v.is_finite() && v > 0.0 => {
                    let mult = match self.size_unit {
                        SizeUnit::Mb => MB as f64,
                        SizeUnit::Gb => GB as f64,
                    };
                    let bytes = (v * mult).round();
                    if !bytes.is_finite() || bytes < 1.0 || bytes > (u64::MAX / 2) as f64 {
                        self.max_size_error = Some("输入的体积上限数值过大或无效".to_owned());
                        has_error = true;
                        None
                    } else {
                        Some(bytes as u64)
                    }
                }
                _ => {
                    self.max_size_error = Some("请输入大于 0 的文件大小数值".to_owned());
                    has_error = true;
                    None
                }
            }
        };

        let parsed_port = match self.port_input.trim().parse::<u16>() {
            Ok(p) if p >= MIN_PORT => p,
            _ => {
                self.port_error = Some(format!("端口号须为 {MIN_PORT} ~ 65535 之间的整数"));
                has_error = true;
                0
            }
        };

        let password = self.password_input.trim().to_owned();
        if self.auth_enabled && password.is_empty() {
            self.auth_error = Some("开启访问保护时，密码不能为空".to_owned());
            has_error = true;
        }

        if has_error {
            return None;
        }

        // Bug 修复：当启动阶段端口冲突触发自动顺延（active_port != configured_port）且用户本次未修改端口框时，
        // 保留原配置文件中的期望端口且不强行切回被占用端口，避免用户仅改密码/目录时把临时随机端口写死进配置。
        let fallback_untouched = !self.port_edited && self.active_port != self.configured_port;
        let (persisted_port, should_restart_port) = if fallback_untouched {
            (self.configured_port, false)
        } else {
            (parsed_port, parsed_port != self.active_port)
        };

        Some(ValidatedSettings {
            config: AppConfig {
                save_dir: self.save_dir.clone(),
                max_upload_bytes,
                port: persisted_port,
                notify_on_receive: self.notify_on_receive,
                auth_enabled: self.auth_enabled,
                password: if self.auth_enabled {
                    password
                } else {
                    String::new()
                },
            },
            should_restart_port,
        })
    }

    pub fn view(&self) -> Element<'_, SettingsMessage> {
        // 1. 默认保存位置卡片
        let save_dir_str = self.save_dir.to_string_lossy().into_owned();
        let mut save_card_col = column![
            text("默认保存位置").size(13.5).color(theme::ON_SURFACE),
            text("访客上传的文件直接存入此目录，重名自动递增序号，绝不覆盖")
                .size(11.5)
                .color(theme::MUTED),
            row![
                text_input("", &save_dir_str)
                    .size(12.5)
                    .padding(Padding::from([8.0, 12.0]))
                    .style(theme::m3_input)
                    .width(Length::Fill),
                button(text("浏览...").size(12.5))
                    .padding(Padding::from([8.0, 16.0]))
                    .style(theme::outlined_button)
                    .on_press(SettingsMessage::BrowseSaveDir),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(6);
        if let Some(err) = &self.save_dir_error {
            save_card_col = save_card_col.push(text(err).size(12).color(theme::ERROR));
        }
        let save_card = container(save_card_col)
            .width(Length::Fill)
            .padding(14)
            .style(theme::glass_card);

        // 2. 单文件上传大小上限卡片
        let size_input = if self.unlimited_size {
            text_input("不限制", &self.max_size_input)
                .size(13)
                .padding(Padding::from([8.0, 12.0]))
                .style(theme::m3_input)
                .width(Length::Fill)
        } else {
            text_input("例如 2", &self.max_size_input)
                .on_input(SettingsMessage::MaxSizeChanged)
                .size(13)
                .padding(Padding::from([8.0, 12.0]))
                .style(theme::m3_input)
                .width(Length::Fill)
        };

        let mb_btn = {
            let b = button(text("MB").size(12))
                .padding(Padding::from([7.0, 14.0]))
                .style(theme::segment_button(self.size_unit == SizeUnit::Mb));
            if self.unlimited_size {
                b
            } else {
                b.on_press(SettingsMessage::SizeUnitSelected(SizeUnit::Mb))
            }
        };
        let gb_btn = {
            let b = button(text("GB").size(12))
                .padding(Padding::from([7.0, 14.0]))
                .style(theme::segment_button(self.size_unit == SizeUnit::Gb));
            if self.unlimited_size {
                b
            } else {
                b.on_press(SettingsMessage::SizeUnitSelected(SizeUnit::Gb))
            }
        };

        let mut size_card_col = column![
            row![
                column![
                    text("单文件上传大小上限")
                        .size(13.5)
                        .color(theme::ON_SURFACE),
                    text("限制其他设备在网页端单次上传单个文件的最大体积")
                        .size(11.5)
                        .color(theme::MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                row![
                    text("不限制").size(12).color(theme::MUTED),
                    toggler(self.unlimited_size)
                        .on_toggle(SettingsMessage::ToggleUnlimited)
                        .size(22)
                        .style(theme::m3_toggler),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![size_input, mb_btn, gb_btn]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(8);
        if let Some(err) = &self.max_size_error {
            size_card_col = size_card_col.push(text(err).size(12).color(theme::ERROR));
        }
        let size_card = container(size_card_col)
            .width(Length::Fill)
            .padding(14)
            .style(theme::glass_card);

        // 3. Web 服务端口卡片
        let mut port_card_col = column![
            row![
                column![
                    text("Web 服务端口").size(13.5).color(theme::ON_SURFACE),
                    text("范围 1024~65535，保存后无缝热重启无需重启软件")
                        .size(11.5)
                        .color(theme::MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                text_input("8080", &self.port_input)
                    .on_input(SettingsMessage::PortChanged)
                    .size(13)
                    .padding(Padding::from([8.0, 12.0]))
                    .style(theme::m3_input)
                    .width(Length::Fixed(104.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(6);
        if self.active_port != self.configured_port {
            port_card_col = port_card_col.push(
                text(format!(
                    "原配置端口 {} 启动时被占用，当前临时运行在 {}（未修改端口则保留原配置）",
                    self.configured_port, self.active_port
                ))
                .size(11.5)
                .color(theme::PRIMARY),
            );
        }
        if let Some(err) = &self.port_error {
            port_card_col = port_card_col.push(text(err).size(12).color(theme::ERROR));
        }
        let port_card = container(port_card_col)
            .width(Length::Fill)
            .padding(14)
            .style(theme::glass_card);

        // 4. 接收文件桌面通知卡片
        let notify_card = container(
            row![
                column![
                    text("接收文件桌面通知").size(13.5).color(theme::ON_SURFACE),
                    text("文件接收完成后弹出系统通知，点击直达保存目录")
                        .size(11.5)
                        .color(theme::MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(self.notify_on_receive)
                    .on_toggle(SettingsMessage::ToggleNotify)
                    .size(22)
                    .style(theme::m3_toggler),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(14)
        .style(theme::glass_card);

        // 5. 访问密码 / PIN 码保护卡片
        let mut auth_card_col = column![
            row![
                column![
                    text("访问密码 / PIN 码保护")
                        .size(13.5)
                        .color(theme::ON_SURFACE),
                    text("开启后局域网访客访问网页前须先验证密码")
                        .size(11.5)
                        .color(theme::MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(self.auth_enabled)
                    .on_toggle(SettingsMessage::ToggleAuth)
                    .size(22)
                    .style(theme::m3_toggler),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if self.auth_enabled {
            let toggle_label = if self.show_password {
                "隐藏"
            } else {
                "显示"
            };
            auth_card_col = auth_card_col.push(
                row![
                    text_input("设置访问密码或 PIN 码", &self.password_input)
                        .secure(!self.show_password)
                        .on_input(SettingsMessage::PasswordChanged)
                        .size(13)
                        .padding(Padding::from([8.0, 12.0]))
                        .style(theme::m3_input)
                        .width(Length::Fill),
                    button(text(toggle_label).size(12.5))
                        .padding(Padding::from([8.0, 14.0]))
                        .style(theme::outlined_button)
                        .on_press(SettingsMessage::TogglePasswordVisible),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if let Some(err) = &self.auth_error {
            auth_card_col = auth_card_col.push(text(err).size(12).color(theme::ERROR));
        }
        let auth_card = container(auth_card_col)
            .width(Length::Fill)
            .padding(14)
            .style(theme::glass_card);

        let mut cards = column![save_card, size_card, port_card, notify_card, auth_card]
            .spacing(10)
            .padding(Padding::from([14.0, 16.0]))
            .width(Length::Fill);

        if let Some(err) = &self.general_error {
            cards = cards.push(text(err).size(12).color(theme::ERROR));
        }

        let body = scrollable(cards)
            .style(theme::subtle_scrollable)
            .width(Length::Fill)
            .height(Length::Fill);

        let save_label = if self.saving {
            "保存中..."
        } else {
            "保存设置"
        };
        let save_btn = {
            let b = button(text(save_label).size(13))
                .padding(Padding::from([8.0, 20.0]))
                .style(theme::filled_button);
            if self.saving {
                b
            } else {
                b.on_press(SettingsMessage::Save)
            }
        };

        let footer = container(
            row![
                Space::new().width(Length::Fill),
                button(text("取消").size(13))
                    .padding(Padding::from([8.0, 16.0]))
                    .style(theme::text_button)
                    .on_press(SettingsMessage::Cancel),
                save_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([12.0, 18.0]))
        .style(theme::settings_bar);

        container(
            column![body, footer]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::settings_shell)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn fallback_port_is_not_overwritten_unless_user_edits_port() {
        let dir = std::env::temp_dir().join(format!(
            "landrop-settings-test-{}",
            crate::state::generate_random_hex(6)
        ));
        fs::create_dir_all(&dir).unwrap();

        let cfg = AppConfig {
            save_dir: dir.clone(),
            port: 8080,
            ..AppConfig::default()
        };

        // 模拟启动时 8080 冲突顺延到 54321，用户仅关闭通知而不修改端口框
        let mut form = SettingsFormState::from_config(&cfg, 54321);
        form.notify_on_receive = false;
        let validated = form.validate_and_build().expect("表单校验应通过");
        assert_eq!(validated.config.port, 8080);
        assert!(!validated.should_restart_port);

        // 用户显式输入新端口 9090 后应触发热重启并持久化新端口
        form.port_input = "9090".to_owned();
        form.port_edited = true;
        let validated2 = form.validate_and_build().expect("修改端口后校验应通过");
        assert_eq!(validated2.config.port, 9090);
        assert!(validated2.should_restart_port);

        let _ = fs::remove_dir_all(&dir);
    }
}
