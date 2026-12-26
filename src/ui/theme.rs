//! Google Material Design 3 浅色毛玻璃桌面主题 Token 与控件样式。
//!
//! 严格固定为通透清爽的浅色主题，配合底层系统合成器毛玻璃（Windows Acrylic/Mica、
//! macOS NSVisualEffectView）呈现与局域网网页端一致的通透高光描边质感。

use iced::widget::{button, container, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

// 基础色彩 Token（与 prototype/styles.css 保持完全一致）
pub const PRIMARY: Color = Color::from_rgb(0.043, 0.341, 0.816); // #0B57D0
pub const PRIMARY_HOVER: Color = Color::from_rgb(0.031, 0.259, 0.627); // #0842A0
pub const PRIMARY_CONTAINER: Color = Color::from_rgba(0.827, 0.890, 0.992, 0.84); // rgba(211,227,253,0.84)

pub const ON_SURFACE: Color = Color::from_rgb(0.094, 0.125, 0.173); // #18202C
pub const ON_SURFACE_VARIANT: Color = Color::from_rgb(0.278, 0.322, 0.388); // #475263
pub const MUTED: Color = Color::from_rgb(0.408, 0.451, 0.522); // #687385
pub const OUTLINE_SOFT: Color = Color::from_rgba(0.580, 0.639, 0.722, 0.48);

pub const ERROR: Color = Color::from_rgb(0.729, 0.102, 0.102); // #BA1A1A
pub const ERROR_BG: Color = Color::from_rgba(0.988, 0.918, 0.910, 0.88);
pub const ERROR_TEXT: Color = Color::from_rgb(0.412, 0.0, 0.020); // #690005

pub const SUCCESS_BG: Color = Color::from_rgba(0.894, 0.961, 0.914, 0.88);
pub const SUCCESS_TEXT: Color = Color::from_rgb(0.039, 0.220, 0.094); // #0A3818

pub const GLASS_SHELL_BG: Color = Color::from_rgba(0.976, 0.988, 1.0, 0.78);
pub const GLASS_SETTINGS_BG: Color = Color::from_rgba(0.965, 0.980, 1.0, 0.82);
pub const GLASS_CARD_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.68);
pub const GLASS_WELL_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.58);
pub const GLASS_WELL_HOVER_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.82);
pub const GLASS_BORDER_LIGHT: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.90);
pub const GLASS_DIVIDER: Color = Color::from_rgba(0.580, 0.639, 0.722, 0.24);

/// 返回固定浅色基础 Theme。
pub fn light_theme() -> Theme {
    Theme::Light
}

/// 透明窗口底层样式，确保系统毛玻璃效果直接透出至卡片后方。
pub fn transparent_daemon_style(_theme: &Theme) -> iced::theme::Style {
    iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: ON_SURFACE,
    }
}

/// 浮窗外层毛玻璃容器（带柔白高光细描边与圆角）。
pub fn flyout_shell(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_SHELL_BG)),
        border: Border {
            color: GLASS_BORDER_LIGHT,
            width: 1.0,
            radius: 18.0.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow {
            color: Color::from_rgba(0.06, 0.09, 0.16, 0.14),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        snap: true,
    }
}

/// 配置小窗外层毛玻璃容器。
pub fn settings_shell(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_SETTINGS_BG)),
        border: Border {
            color: GLASS_BORDER_LIGHT,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 配置页顶栏/底栏轻磨砂条。
pub fn settings_bar(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.52))),
        border: Border {
            color: GLASS_DIVIDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 分组毛玻璃设置卡片。
pub fn glass_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_CARD_BG)),
        border: Border {
            color: GLASS_BORDER_LIGHT,
            width: 1.0,
            radius: 14.0.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow {
            color: Color::from_rgba(0.06, 0.09, 0.16, 0.04),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        snap: true,
    }
}

/// 图标浅白玻璃徽标盒。
pub fn emblem_box(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if active {
            PRIMARY
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.90)
        })),
        border: Border {
            color: if active { PRIMARY } else { GLASS_BORDER_LIGHT },
            width: 1.0,
            radius: 14.0.into(),
        },
        text_color: Some(if active { Color::WHITE } else { PRIMARY }),
        shadow: Shadow {
            color: Color::from_rgba(0.043, 0.341, 0.816, 0.12),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
        snap: true,
    }
}

/// 上传浮窗底部状态提示胶囊。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Neutral,
    Success,
    Error,
}

pub fn status_pill(tone: StatusTone) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (bg, border, text) = match tone {
            StatusTone::Neutral => (
                Color::from_rgba(1.0, 1.0, 1.0, 0.60),
                Color::from_rgba(1.0, 1.0, 1.0, 0.82),
                ON_SURFACE_VARIANT,
            ),
            StatusTone::Success => (
                SUCCESS_BG,
                Color::from_rgba(0.075, 0.451, 0.200, 0.24),
                SUCCESS_TEXT,
            ),
            StatusTone::Error => (
                ERROR_BG,
                Color::from_rgba(0.729, 0.102, 0.102, 0.24),
                ERROR_TEXT,
            ),
        };
        container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border,
                width: 1.0,
                radius: 10.0.into(),
            },
            text_color: Some(text),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// 拖拽与点击上传区域按钮样式（拖入悬停时高亮 Primary Container）。
pub fn dropzone_button(is_drag_hover: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_color, border_width) = if is_drag_hover {
            (PRIMARY_CONTAINER, PRIMARY, 2.0)
        } else if hovered {
            (GLASS_WELL_HOVER_BG, PRIMARY, 1.5)
        } else {
            (
                GLASS_WELL_BG,
                Color::from_rgba(0.043, 0.341, 0.816, 0.30),
                1.5,
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: ON_SURFACE,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 16.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// 右上角圆形关闭按钮。
pub fn icon_close_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.82))),
        button::Status::Pressed => {
            Some(Background::Color(Color::from_rgba(0.88, 0.92, 0.97, 0.90)))
        }
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => ON_SURFACE,
            _ => ON_SURFACE_VARIANT,
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 15.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// M3 主填充胶囊按钮。
pub fn filled_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => PRIMARY_HOVER,
        button::Status::Disabled => Color::from_rgba(0.043, 0.341, 0.816, 0.45),
        button::Status::Active => PRIMARY,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.043, 0.341, 0.816, 0.22),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 10.0,
        },
        snap: true,
    }
}

/// M3 描边毛玻璃胶囊按钮。
pub fn outlined_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Color::from_rgba(1.0, 1.0, 1.0, 0.96), PRIMARY)
        }
        button::Status::Disabled => (Color::from_rgba(0.92, 0.94, 0.97, 0.55), GLASS_DIVIDER),
        button::Status::Active => (Color::from_rgba(1.0, 1.0, 1.0, 0.78), OUTLINE_SOFT),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if matches!(status, button::Status::Disabled) {
            MUTED
        } else {
            PRIMARY
        },
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// M3 文本胶囊按钮（取消）。
pub fn text_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.72)))
        }
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => ON_SURFACE,
            _ => ON_SURFACE_VARIANT,
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 18.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 分段单位选择按钮（MB / GB）。
pub fn segment_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let disabled = matches!(status, button::Status::Disabled);
        let bg = if selected {
            Color::from_rgba(1.0, 1.0, 1.0, if disabled { 0.5 } else { 0.96 })
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.65)
        } else {
            Color::from_rgba(0.92, 0.945, 0.98, 0.65)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if disabled {
                MUTED
            } else if selected {
                PRIMARY
            } else {
                ON_SURFACE_VARIANT
            },
            border: Border {
                color: if selected && !disabled {
                    PRIMARY
                } else {
                    OUTLINE_SOFT
                },
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// M3 浅色毛玻璃输入框样式。
pub fn m3_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let (bg, border_color) = match status {
        text_input::Status::Focused { .. } => (Color::from_rgba(1.0, 1.0, 1.0, 0.98), PRIMARY),
        text_input::Status::Hovered => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.92),
            Color::from_rgba(0.043, 0.341, 0.816, 0.45),
        ),
        text_input::Status::Disabled => (Color::from_rgba(0.89, 0.91, 0.95, 0.60), GLASS_DIVIDER),
        text_input::Status::Active => (Color::from_rgba(1.0, 1.0, 1.0, 0.86), OUTLINE_SOFT),
    };
    text_input::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: ON_SURFACE_VARIANT,
        placeholder: MUTED,
        value: if matches!(status, text_input::Status::Disabled) {
            MUTED
        } else {
            ON_SURFACE
        },
        selection: PRIMARY_CONTAINER,
    }
}

/// M3 开关控件样式。
pub fn m3_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let is_toggled = matches!(
        status,
        toggler::Status::Active { is_toggled: true }
            | toggler::Status::Hovered { is_toggled: true }
            | toggler::Status::Disabled { is_toggled: true }
    );
    let hovered = matches!(status, toggler::Status::Hovered { .. });

    toggler::Style {
        background: Background::Color(if is_toggled {
            if hovered { PRIMARY_HOVER } else { PRIMARY }
        } else {
            Color::from_rgba(0.84, 0.87, 0.92, 0.85)
        }),
        background_border_width: 1.5,
        background_border_color: if is_toggled {
            PRIMARY
        } else {
            Color::from_rgb(0.486, 0.529, 0.596)
        },
        foreground: Background::Color(if is_toggled {
            Color::WHITE
        } else {
            Color::from_rgb(0.486, 0.529, 0.596)
        }),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(ON_SURFACE_VARIANT),
        border_radius: Some(13.0.into()),
        padding_ratio: 0.12,
    }
}
