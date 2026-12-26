//! Google Material Design 3 浅色毛玻璃桌面主题 Token 与控件样式。
//!
//! 严格固定为通透清爽的浅色主题，配合底层系统合成器毛玻璃（Windows 11 浅色 Acrylic/Mica、
//! macOS NSVisualEffectView）呈现与局域网网页端一致的通透高光描边质感。
//!
//! Bug 修复说明（`tiny-skia` 局部重绘阴影叠加与悬停方框错误）：
//! `iced_tiny_skia 0.14.1` 在 `Engine::draw_quad` 中绘制 `Quad.shadow` 时传入了 `clip_mask = None`，
//! 导致局部脏矩形重绘（如鼠标悬停按钮、切换开关、输入文字）时，父容器阴影会无视脏区裁剪被反复叠加在
//! 非脏区像素上，产生卡片变黑变紫与控件周围亮白方框的视觉污染。因此所有组件样式统一将 `Shadow` 设为
//! `Shadow::default()`（透明零阴影），窗口外投影交由操作系统 DWM / WindowServer 硬件原生渲染，
//! 卡片与按钮层次则通过清晰的高光描边与 Tonal 浅色对比表达。

use std::sync::atomic::{AtomicBool, Ordering};

use iced::gradient::Linear;
use iced::widget::{button, container, scrollable, text_input, toggler};
use iced::{Background, Border, Color, Gradient, Shadow, Theme};

/// 标记当前 Windows 环境是否支持 Win11 硬件圆角裁剪（`DWMWCP_ROUND`）；Win10 下自动降级为直角细边框贴合窗口外缘。
static WINDOWS_ROUNDED_CORNERS: AtomicBool = AtomicBool::new(true);

#[cfg(target_os = "windows")]
pub fn set_windows_rounded_corners_supported(supported: bool) {
    WINDOWS_ROUNDED_CORNERS.store(supported, Ordering::Relaxed);
}

// 基础色彩 Token（与网页端 Material Design 3 浅色毛玻璃体系保持一致）
pub const PRIMARY: Color = Color::from_rgb(0.043, 0.341, 0.816); // #0B57D0
pub const PRIMARY_HOVER: Color = Color::from_rgb(0.031, 0.259, 0.627); // #0842A0
pub const PRIMARY_CONTAINER: Color = Color::from_rgba(0.847, 0.906, 0.996, 0.92); // #D8E7FE

pub const ON_SURFACE: Color = Color::from_rgb(0.094, 0.125, 0.173); // #18202C
pub const ON_SURFACE_VARIANT: Color = Color::from_rgb(0.278, 0.322, 0.388); // #475263
pub const MUTED: Color = Color::from_rgb(0.408, 0.451, 0.522); // #687385
pub const OUTLINE_SOFT: Color = Color::from_rgba(0.580, 0.639, 0.722, 0.44);

pub const ERROR: Color = Color::from_rgb(0.729, 0.102, 0.102); // #BA1A1A
pub const ERROR_BG: Color = Color::from_rgba(0.992, 0.925, 0.918, 0.92);
pub const ERROR_HOVER_BG: Color = Color::from_rgba(0.988, 0.894, 0.886, 0.96);
pub const ERROR_TEXT: Color = Color::from_rgb(0.412, 0.0, 0.020); // #690005

pub const SUCCESS_BG: Color = Color::from_rgba(0.902, 0.965, 0.922, 0.92);
pub const SUCCESS_TEXT: Color = Color::from_rgb(0.039, 0.220, 0.094); // #0A3818

// Bug 修复（毛玻璃层次与白底通透质感优化）：
// 弹窗底层采用始终在线的实时高透明浅白冰蓝 Acrylic 模糊（不随失焦退化），上层容器通过柔和的
// 对角玻璃高光渐变（左上通透亮白高光 -> 中央清澈透底 -> 右下淡冷冰蓝折射）配合 1px 内侧亮白高光描边，
// 在纯白背景下依然呈现清晰的立体磨砂玻璃质感（杜绝发灰死白），在彩色/深色/文字背景下清晰透出实时模糊。
#[cfg(target_os = "windows")]
pub const GLASS_SETTINGS_BG: Color = Color::from_rgba(0.953, 0.976, 1.0, 0.16);
#[cfg(not(target_os = "windows"))]
pub const GLASS_SETTINGS_BG: Color = Color::from_rgba(0.961, 0.976, 0.996, 0.42);

pub const GLASS_CARD_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.62);
pub const GLASS_WELL_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.34);
pub const GLASS_WELL_HOVER_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.58);
pub const GLASS_BORDER_LIGHT: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.88);
pub const GLASS_BORDER_CARD: Color = Color::from_rgba(0.720, 0.800, 0.910, 0.54);
pub const GLASS_DIVIDER: Color = Color::from_rgba(0.450, 0.515, 0.610, 0.18);

/// 构造浮窗与右键菜单共用的斜向浅色磨砂玻璃光泽渐变（135° 左上亮白受光 -> 中央高透直显实时模糊 -> 右下微冷冰蓝折射）。
fn frosted_glass_gradient(is_menu: bool) -> Background {
    let (top_alpha, mid_alpha, bot_alpha) = if cfg!(target_os = "windows") {
        if is_menu {
            (0.36, 0.12, 0.24)
        } else {
            (0.34, 0.10, 0.22)
        }
    } else if is_menu {
        (0.52, 0.30, 0.40)
    } else {
        (0.48, 0.28, 0.38)
    };

    let linear = Linear::new(std::f32::consts::FRAC_PI_4 * 3.0)
        .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, top_alpha))
        .add_stop(0.48, Color::from_rgba(0.955, 0.980, 1.0, mid_alpha))
        .add_stop(1.0, Color::from_rgba(0.840, 0.915, 1.0, bot_alpha));

    Background::Gradient(Gradient::Linear(linear))
}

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

/// 浮窗外层毛玻璃容器（无边框上传浮窗）。
///
/// Bug 修复：Windows 11 由 DWM `CornerPreference::Round` 对窗口本体执行 8px 硬件圆角裁剪与外阴影绘制，
/// 外层叠加 `DWMWA_BORDER_COLOR` 冷冰蓝细边，内层叠加 1px 亮白镜面高光内边与对角玻璃光泽渐变；
/// Windows 10 无硬件圆角裁剪，自动降级为直角满铺与冷冰蓝外边框，杜绝四角露出直角尖角。
pub fn flyout_shell(_theme: &Theme) -> container::Style {
    let (radius, border_color) = if cfg!(target_os = "windows") {
        if WINDOWS_ROUNDED_CORNERS.load(Ordering::Relaxed) {
            (8.0, GLASS_BORDER_LIGHT)
        } else {
            (0.0, Color::from_rgba(0.722, 0.800, 0.902, 0.92))
        }
    } else {
        (16.0, GLASS_BORDER_LIGHT)
    };
    container::Style {
        background: Some(frosted_glass_gradient(false)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 托盘右键自绘浅色毛玻璃菜单外层容器。
pub fn tray_menu_shell(_theme: &Theme) -> container::Style {
    let (radius, border_color) = if cfg!(target_os = "windows") {
        if WINDOWS_ROUNDED_CORNERS.load(Ordering::Relaxed) {
            (8.0, GLASS_BORDER_LIGHT)
        } else {
            (0.0, Color::from_rgba(0.722, 0.800, 0.902, 0.92))
        }
    } else {
        (13.0, GLASS_BORDER_LIGHT)
    };
    container::Style {
        background: Some(frosted_glass_gradient(true)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 托盘毛玻璃菜单内的细分隔线。
pub fn menu_divider(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_DIVIDER)),
        border: Border::default(),
        text_color: None,
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 托盘毛玻璃菜单常规操作项按钮。
pub fn menu_item_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.64))),
        button::Status::Pressed => Some(Background::Color(Color::from_rgba(
            0.847, 0.906, 0.996, 0.76,
        ))),
        _ => None,
    };
    let border_color = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Color::from_rgba(0.043, 0.341, 0.816, 0.16)
        }
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: bg,
        text_color: match status {
            button::Status::Disabled => MUTED,
            _ => ON_SURFACE,
        },
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 托盘毛玻璃菜单危险操作项按钮（清空共享 / 退出）。
pub fn menu_danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(ERROR_BG)),
        button::Status::Pressed => Some(Background::Color(ERROR_HOVER_BG)),
        _ => None,
    };
    let border_color = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Color::from_rgba(0.729, 0.102, 0.102, 0.22)
        }
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: bg,
        text_color: ERROR,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 配置小窗外层毛玻璃容器。
pub fn settings_shell(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_SETTINGS_BG)),
        border: Border::default(),
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 配置页底栏轻磨砂操作条。
pub fn settings_bar(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.56))),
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

/// 分组毛玻璃设置卡片（纯描边层次，零软件阴影避免 `tiny-skia` 脏区叠加）。
pub fn glass_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(GLASS_CARD_BG)),
        border: Border {
            color: GLASS_BORDER_CARD,
            width: 1.0,
            radius: 13.0.into(),
        },
        text_color: Some(ON_SURFACE),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 上传图标浅白玻璃徽标盒。
pub fn emblem_box(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if active {
            PRIMARY
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.86)
        })),
        border: Border {
            color: if active {
                PRIMARY
            } else {
                Color::from_rgba(0.043, 0.341, 0.816, 0.20)
            },
            width: 1.0,
            radius: 14.0.into(),
        },
        text_color: Some(if active { Color::WHITE } else { PRIMARY }),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// 上传浮窗瞬态提示胶囊。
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
                Color::from_rgba(1.0, 1.0, 1.0, 0.78),
                GLASS_BORDER_CARD,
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
            (Color::from_rgba(0.847, 0.906, 0.996, 0.78), PRIMARY, 2.0)
        } else if hovered {
            (GLASS_WELL_HOVER_BG, PRIMARY, 1.5)
        } else {
            (
                GLASS_WELL_BG,
                Color::from_rgba(0.043, 0.341, 0.816, 0.34),
                1.5,
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: ON_SURFACE,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 14.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// 右上角圆形关闭按钮。
pub fn icon_close_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.64))),
        button::Status::Pressed => {
            Some(Background::Color(Color::from_rgba(0.88, 0.92, 0.97, 0.80)))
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
            radius: 14.0.into(),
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
        shadow: Shadow::default(),
        snap: true,
    }
}

/// M3 描边毛玻璃胶囊按钮。
pub fn outlined_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Color::from_rgba(1.0, 1.0, 1.0, 0.98), PRIMARY)
        }
        button::Status::Disabled => (Color::from_rgba(0.92, 0.94, 0.97, 0.65), GLASS_DIVIDER),
        button::Status::Active => (Color::from_rgba(1.0, 1.0, 1.0, 0.88), OUTLINE_SOFT),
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
            Some(Background::Color(Color::from_rgba(0.91, 0.94, 0.98, 0.85)))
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
            Color::from_rgba(0.90, 0.945, 1.0, if disabled { 0.55 } else { 0.98 })
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.92)
        } else {
            Color::from_rgba(0.94, 0.96, 0.99, 0.82)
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
        text_input::Status::Focused { .. } => (Color::from_rgba(1.0, 1.0, 1.0, 0.99), PRIMARY),
        text_input::Status::Hovered => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.96),
            Color::from_rgba(0.043, 0.341, 0.816, 0.48),
        ),
        text_input::Status::Disabled => (Color::from_rgba(0.91, 0.93, 0.96, 0.72), GLASS_DIVIDER),
        text_input::Status::Active => (Color::from_rgba(1.0, 1.0, 1.0, 0.92), OUTLINE_SOFT),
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
            Color::from_rgba(0.86, 0.89, 0.94, 0.90)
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

/// 轻盈透明滚动条样式（显式置零 `AutoScroll.shadow`，杜绝默认样式残留阴影）。
pub fn subtle_scrollable(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        }
        | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        } => Color::from_rgba(0.42, 0.49, 0.59, 0.52),
        _ => Color::from_rgba(0.55, 0.62, 0.72, 0.30),
    };

    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(GLASS_CARD_BG),
            border: Border {
                color: GLASS_BORDER_CARD,
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
            icon: ON_SURFACE_VARIANT,
        },
    }
}
