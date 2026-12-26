//! Iced Daemon 桌面多窗口状态机、系统级毛玻璃合成、托盘锚点计算与按需窗口销毁。

pub mod settings_win;
pub mod theme;
pub mod upload_box;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use iced::widget::container;
use iced::{Element, Font, Point, Size, Subscription, Task, Theme, window};
use tokio::sync::{Mutex as AsyncMutex, mpsc};

use crate::config::AppConfig;
use crate::notify;
use crate::server::{ServerController, ServerStartOutcome};
use crate::single_instance::SingleInstanceGuard;
use crate::state::{AppState, ReceivedFileEvent, SseEvent, cleanup_part_files};
use crate::tray::{
    TrayAnchorRect, TrayController, TrayMenuCommand, TrayUiEvent, copy_text_to_clipboard,
    open_save_directory, open_target_detached,
};
use crate::ui::settings_win::{
    SETTINGS_WIN_HEIGHT, SETTINGS_WIN_WIDTH, SettingsFormState, SettingsMessage,
};
use crate::ui::upload_box::{
    UPLOAD_BOX_HEIGHT, UPLOAD_BOX_WIDTH, UploadBoxMessage, UploadBoxState,
};

/// 启动期一次性移交给 `iced::daemon` 的核心运行期句柄集合。
pub struct RuntimeBootstrap {
    pub app_state: Arc<AppState>,
    pub tray: TrayController,
    pub tray_rx: mpsc::UnboundedReceiver<TrayUiEvent>,
    pub wake_rx: mpsc::UnboundedReceiver<()>,
    pub received_rx: mpsc::UnboundedReceiver<ReceivedFileEvent>,
    pub single_instance: SingleInstanceGuard,
}

thread_local! {
    // TrayIcon 绑定主线程（!Send），而 run_daemon 与 boot 均运行在主线程上，使用 thread_local 安全移交
    static BOOTSTRAP: RefCell<Option<RuntimeBootstrap>> = const { RefCell::new(None) };
}
static EVENT_STREAMS: OnceLock<Mutex<Option<EventChannels>>> = OnceLock::new();

struct EventChannels {
    tray_rx: mpsc::UnboundedReceiver<TrayUiEvent>,
    wake_rx: mpsc::UnboundedReceiver<()>,
    received_rx: mpsc::UnboundedReceiver<ReceivedFileEvent>,
    state_rx: tokio::sync::broadcast::Receiver<SseEvent>,
}

/// 启动桌面后台守护模式（启动阶段零窗口分配，关闭窗口彻底销毁释放内存）。
pub fn run_daemon(mut bootstrap: RuntimeBootstrap) -> iced::Result {
    let state_rx = bootstrap.app_state.subscribe_events();
    let channels = EventChannels {
        tray_rx: std::mem::replace(&mut bootstrap.tray_rx, mpsc::unbounded_channel().1),
        wake_rx: std::mem::replace(&mut bootstrap.wake_rx, mpsc::unbounded_channel().1),
        received_rx: std::mem::replace(&mut bootstrap.received_rx, mpsc::unbounded_channel().1),
        state_rx,
    };

    let _ = EVENT_STREAMS.set(Mutex::new(Some(channels)));
    BOOTSTRAP.with(|slot| {
        *slot.borrow_mut() = Some(bootstrap);
    });

    iced::daemon(
        LanDropDaemon::boot,
        LanDropDaemon::update,
        LanDropDaemon::view,
    )
    .title(LanDropDaemon::title)
    .theme(LanDropDaemon::theme)
    .style(LanDropDaemon::style)
    .default_font(platform_default_font())
    .antialiasing(true)
    .subscription(LanDropDaemon::subscription)
    .run()
}

fn platform_default_font() -> Font {
    #[cfg(target_os = "windows")]
    {
        Font::with_name("Microsoft YaHei UI")
    }
    #[cfg(target_os = "macos")]
    {
        Font::with_name("PingFang SC")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Font::DEFAULT
    }
}

#[derive(Debug, Clone)]
enum Message {
    ServerStarted(Result<(u16, bool), String>),
    TrayEvent(TrayUiEvent),
    InstanceWoken,
    FileReceived(ReceivedFileEvent),
    StateBroadcast(SseEvent),
    WindowEvent(window::Id, window::Event),
    UploadBox(UploadBoxMessage),
    FilesPicked(Vec<PathBuf>),
    Settings(SettingsMessage),
    SaveDirPicked(Option<PathBuf>),
    SettingsApplied(Result<AppConfig, String>),
    ShutdownCompleted,
    NoOp,
}

struct UploadWindow {
    id: window::Id,
    state: UploadBoxState,
}

struct SettingsWindow {
    id: window::Id,
    form: SettingsFormState,
}

struct LanDropDaemon {
    app_state: Arc<AppState>,
    server: Arc<AsyncMutex<Option<ServerController>>>,
    tray: TrayController,
    _single_instance: SingleInstanceGuard,
    upload_win: Option<UploadWindow>,
    settings_win: Option<SettingsWindow>,
    last_anchor: Option<TrayAnchorRect>,
    quitting: bool,
}

impl LanDropDaemon {
    fn boot() -> (Self, Task<Message>) {
        let boot = BOOTSTRAP
            .with(|slot| slot.borrow_mut().take())
            .expect("RuntimeBootstrap 必须仅初始化一次");

        let app_state = boot.app_state;
        let preferred_port = app_state.config().port;
        let server: Arc<AsyncMutex<Option<ServerController>>> = Arc::new(AsyncMutex::new(None));
        let server_clone = Arc::clone(&server);
        let state_clone = Arc::clone(&app_state);

        let start_server_task = Task::perform(
            async move {
                match ServerController::start(state_clone, preferred_port).await {
                    Ok(ServerStartOutcome {
                        controller,
                        actual_port,
                        port_fallback,
                    }) => {
                        *server_clone.lock().await = Some(controller);
                        Ok((actual_port, port_fallback))
                    }
                    Err(err) => Err(format!("启动后台 Web 服务失败：{err}")),
                }
            },
            Message::ServerStarted,
        );

        let daemon = Self {
            app_state,
            server,
            tray: boot.tray,
            _single_instance: boot.single_instance,
            upload_win: None,
            settings_win: None,
            last_anchor: None,
            quitting: false,
        };

        (daemon, start_server_task)
    }

    fn title(&self, window_id: window::Id) -> String {
        if self.upload_win.as_ref().is_some_and(|w| w.id == window_id) {
            return "LanDrop · 共享文件".to_owned();
        }
        if self
            .settings_win
            .as_ref()
            .is_some_and(|w| w.id == window_id)
        {
            return "LanDrop · 偏好设置".to_owned();
        }
        "LanDrop".to_owned()
    }

    fn theme(&self, _window_id: window::Id) -> Theme {
        theme::light_theme()
    }

    fn style(&self, theme: &Theme) -> iced::theme::Style {
        theme::transparent_daemon_style(theme)
    }

    fn subscription(&self) -> Subscription<Message> {
        let win_sub = window::events().map(|(id, evt)| Message::WindowEvent(id, evt));
        let bridge_sub = Subscription::run(daemon_event_stream);
        Subscription::batch([win_sub, bridge_sub])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ServerStarted(Ok((actual_port, port_fallback))) => {
                self.tray.refresh_menu_and_tooltip();
                if port_fallback {
                    notify::notify_port_fallback(self.app_state.config().port, actual_port);
                }
                Task::none()
            }
            Message::ServerStarted(Err(_)) => Task::none(),

            Message::TrayEvent(event) => self.handle_tray_event(event),

            Message::InstanceWoken => {
                let anchor = self.tray.anchor_rect().or(self.last_anchor);
                if let Some(win) = &self.upload_win {
                    window::gain_focus(win.id)
                } else {
                    self.open_upload_window(anchor)
                }
            }

            Message::FileReceived(ev) => {
                if self.app_state.config().notify_on_receive {
                    notify::notify_file_received(&ev.saved_name, ev.size, &ev.save_dir);
                }
                Task::none()
            }

            Message::StateBroadcast(SseEvent::FilesUpdated) => {
                self.tray.refresh_menu_and_tooltip();
                if let Some(win) = &mut self.upload_win {
                    let count = self.app_state.list_shared_files_pruned().len();
                    if win.state.status_tone == theme::StatusTone::Neutral {
                        win.state.sync_shared_count(count);
                    }
                }
                Task::none()
            }
            Message::StateBroadcast(SseEvent::ConfigUpdated | SseEvent::AuthChanged) => {
                self.tray.refresh_menu_and_tooltip();
                Task::none()
            }

            Message::WindowEvent(id, event) => self.handle_window_event(id, event),

            Message::UploadBox(UploadBoxMessage::CloseClicked) => self.close_upload_window(),

            Message::UploadBox(UploadBoxMessage::DropzoneClicked) => Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("选择要对外共享的文件")
                        .pick_files()
                        .await
                        .map(|handles| {
                            handles
                                .into_iter()
                                .map(|h| h.path().to_path_buf())
                                .collect()
                        })
                        .unwrap_or_default()
                },
                Message::FilesPicked,
            ),

            Message::FilesPicked(paths) => {
                if !paths.is_empty() {
                    let res = self.app_state.add_shared_paths(&paths);
                    if let Some(win) = &mut self.upload_win {
                        win.state.record_add_result(&res, false);
                    }
                    self.tray.refresh_menu_and_tooltip();
                }
                Task::none()
            }

            Message::Settings(msg) => self.handle_settings_message(msg),

            Message::SaveDirPicked(Some(dir)) => {
                if let Some(win) = &mut self.settings_win {
                    win.form.save_dir = dir;
                    win.form.save_dir_error = None;
                }
                Task::none()
            }
            Message::SaveDirPicked(None) => Task::none(),

            Message::SettingsApplied(Ok(saved_cfg)) => {
                self.app_state.apply_config(saved_cfg);
                self.tray.refresh_menu_and_tooltip();
                self.close_settings_window()
            }
            Message::SettingsApplied(Err(err_msg)) => {
                if let Some(win) = &mut self.settings_win {
                    win.form.saving = false;
                    if err_msg.contains("端口") {
                        win.form.port_error = Some(err_msg);
                    } else {
                        win.form.general_error = Some(err_msg);
                    }
                }
                Task::none()
            }

            Message::ShutdownCompleted => iced::exit(),
            Message::NoOp => Task::none(),
        }
    }

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        if let Some(win) = &self.upload_win
            && win.id == window_id
        {
            return win.state.view().map(Message::UploadBox);
        }
        if let Some(win) = &self.settings_win
            && win.id == window_id
        {
            return win.form.view().map(Message::Settings);
        }
        container(iced::widget::Space::new()).into()
    }

    fn handle_tray_event(&mut self, event: TrayUiEvent) -> Task<Message> {
        match event {
            TrayUiEvent::LeftClick { anchor } => {
                self.last_anchor = Some(anchor);
                if self.upload_win.is_some() {
                    self.close_upload_window()
                } else {
                    self.open_upload_window(Some(anchor))
                }
            }
            TrayUiEvent::RightClick => {
                // 产品强约束：右键点击托盘时若上传浮窗已打开，先立即关闭销毁并同步刷新右键菜单
                let close_task = self.close_upload_window();
                self.tray.refresh_menu_and_tooltip();
                close_task
            }
            TrayUiEvent::MenuCommand(cmd) => self.handle_menu_command(cmd),
        }
    }

    fn handle_menu_command(&mut self, cmd: TrayMenuCommand) -> Task<Message> {
        match cmd {
            TrayMenuCommand::CopyAddress(url) => {
                let _ = copy_text_to_clipboard(&url);
                Task::none()
            }
            TrayMenuCommand::OpenInBrowser => {
                let port = self.app_state.active_port();
                open_target_detached(format!("http://127.0.0.1:{port}"));
                Task::none()
            }
            TrayMenuCommand::OpenSaveDir => {
                let dir = self.app_state.config().save_dir;
                open_save_directory(&dir);
                Task::none()
            }
            TrayMenuCommand::UnshareFile(id) => {
                let _ = self.app_state.remove_shared_file(&id);
                self.tray.refresh_menu_and_tooltip();
                if let Some(win) = &mut self.upload_win {
                    win.state
                        .sync_shared_count(self.app_state.list_shared_files_pruned().len());
                }
                Task::none()
            }
            TrayMenuCommand::ClearAllShared => {
                let _ = self.app_state.clear_shared_files();
                self.tray.refresh_menu_and_tooltip();
                if let Some(win) = &mut self.upload_win {
                    win.state.sync_shared_count(0);
                }
                Task::none()
            }
            TrayMenuCommand::OpenSettings => self.open_settings_window(),
            TrayMenuCommand::QuitApp => self.begin_graceful_quit(),
        }
    }

    fn handle_window_event(&mut self, id: window::Id, event: window::Event) -> Task<Message> {
        // 严格遵守“纯粹上传浮窗”交互约束：不响应 Unfocused 与 Esc，仅处理拖拽、显式关闭与已销毁清理
        if let Some(win) = &mut self.upload_win
            && win.id == id
        {
            return match event {
                window::Event::FileHovered(_) => {
                    win.state.is_drag_hover = true;
                    Task::none()
                }
                window::Event::FilesHoveredLeft => {
                    win.state.is_drag_hover = false;
                    Task::none()
                }
                window::Event::FileDropped(path) => {
                    win.state.is_drag_hover = false;
                    let res = self.app_state.add_shared_paths(&[path]);
                    win.state.record_add_result(&res, true);
                    self.tray.refresh_menu_and_tooltip();
                    Task::none()
                }
                window::Event::CloseRequested => self.close_upload_window(),
                window::Event::Closed => {
                    self.upload_win = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }

        if let Some(win) = &self.settings_win
            && win.id == id
        {
            return match event {
                window::Event::CloseRequested => self.close_settings_window(),
                window::Event::Closed => {
                    self.settings_win = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }

        Task::none()
    }

    fn handle_settings_message(&mut self, msg: SettingsMessage) -> Task<Message> {
        let Some(win) = &mut self.settings_win else {
            return Task::none();
        };

        match msg {
            SettingsMessage::BrowseSaveDir => {
                let initial = win.form.save_dir.clone();
                Task::perform(
                    async move {
                        let mut dialog =
                            rfd::AsyncFileDialog::new().set_title("选择默认接收文件夹");
                        if initial.is_dir() {
                            dialog = dialog.set_directory(&initial);
                        }
                        dialog.pick_folder().await.map(|h| h.path().to_path_buf())
                    },
                    Message::SaveDirPicked,
                )
            }
            SettingsMessage::ToggleUnlimited(on) => {
                win.form.unlimited_size = on;
                win.form.max_size_error = None;
                Task::none()
            }
            SettingsMessage::MaxSizeChanged(val) => {
                win.form.max_size_input = val;
                win.form.max_size_error = None;
                Task::none()
            }
            SettingsMessage::SizeUnitSelected(unit) => {
                win.form.size_unit = unit;
                win.form.max_size_error = None;
                Task::none()
            }
            SettingsMessage::PortChanged(val) => {
                win.form.port_input = val;
                win.form.port_error = None;
                Task::none()
            }
            SettingsMessage::ToggleNotify(on) => {
                win.form.notify_on_receive = on;
                Task::none()
            }
            SettingsMessage::ToggleAuth(on) => {
                win.form.auth_enabled = on;
                win.form.auth_error = None;
                Task::none()
            }
            SettingsMessage::PasswordChanged(val) => {
                win.form.password_input = val;
                win.form.auth_error = None;
                Task::none()
            }
            SettingsMessage::TogglePasswordVisible => {
                win.form.show_password = !win.form.show_password;
                Task::none()
            }
            SettingsMessage::Cancel => self.close_settings_window(),
            SettingsMessage::Save => {
                let Some(candidate) = win.form.validate_and_build() else {
                    return Task::none();
                };
                win.form.saving = true;

                let server = Arc::clone(&self.server);
                let current_port = self.app_state.active_port();
                Task::perform(
                    async move {
                        // 若端口变更，先预绑定并无缝热重启；端口冲突时直接返回错误并保留原服务运行
                        if candidate.port != current_port {
                            let mut guard = server.lock().await;
                            if let Some(ctrl) = guard.as_mut() {
                                ctrl.restart_on_port(candidate.port).await?;
                            }
                        }
                        candidate.save().map_err(|err| err.to_string())?;
                        Ok(candidate)
                    },
                    Message::SettingsApplied,
                )
            }
        }
    }

    fn open_upload_window(&mut self, anchor: Option<TrayAnchorRect>) -> Task<Message> {
        let position = calculate_upload_box_position(anchor);
        let shared_count = self.app_state.list_shared_files_pruned().len();

        let settings = window::Settings {
            size: Size::new(UPLOAD_BOX_WIDTH, UPLOAD_BOX_HEIGHT),
            position: window::Position::Specific(position),
            resizable: false,
            decorations: false,
            transparent: true,
            blur: true,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            icon: build_window_icon(),
            platform_specific: platform_window_settings(true),
            ..window::Settings::default()
        };

        let (id, open_task) = window::open(settings);
        self.upload_win = Some(UploadWindow {
            id,
            state: UploadBoxState::new(shared_count),
        });

        let vibrancy_task = window::run(id, |win| {
            apply_native_frosted_glass(win, true);
        })
        .map(|()| Message::NoOp);

        Task::batch([open_task.map(|_| Message::NoOp), vibrancy_task])
    }

    fn close_upload_window(&mut self) -> Task<Message> {
        if let Some(win) = self.upload_win.take() {
            window::close(win.id)
        } else {
            Task::none()
        }
    }

    fn open_settings_window(&mut self) -> Task<Message> {
        if let Some(existing) = &self.settings_win {
            return window::gain_focus(existing.id);
        }

        let cfg = self.app_state.config();
        let active_port = self.app_state.active_port();
        let form = SettingsFormState::from_config(&cfg, active_port);

        let settings = window::Settings {
            size: Size::new(SETTINGS_WIN_WIDTH, SETTINGS_WIN_HEIGHT),
            position: window::Position::Centered,
            resizable: false,
            minimizable: false,
            decorations: true,
            transparent: true,
            blur: true,
            level: window::Level::Normal,
            exit_on_close_request: false,
            icon: build_window_icon(),
            platform_specific: platform_window_settings(false),
            ..window::Settings::default()
        };

        let (id, open_task) = window::open(settings);
        self.settings_win = Some(SettingsWindow { id, form });

        let vibrancy_task = window::run(id, |win| {
            apply_native_frosted_glass(win, false);
        })
        .map(|()| Message::NoOp);

        Task::batch([open_task.map(|_| Message::NoOp), vibrancy_task])
    }

    fn close_settings_window(&mut self) -> Task<Message> {
        if let Some(win) = self.settings_win.take() {
            window::close(win.id)
        } else {
            Task::none()
        }
    }

    fn begin_graceful_quit(&mut self) -> Task<Message> {
        if self.quitting {
            return Task::none();
        }
        self.quitting = true;

        let close_upload = self.close_upload_window();
        let close_settings = self.close_settings_window();

        let server = Arc::clone(&self.server);
        let save_dir = self.app_state.config().save_dir;
        let shutdown_task = Task::perform(
            async move {
                let mut guard = server.lock().await;
                if let Some(mut ctrl) = guard.take() {
                    ctrl.shutdown().await;
                }
                let _ = cleanup_part_files(&save_dir);
            },
            |()| Message::ShutdownCompleted,
        );

        Task::batch([close_upload, close_settings, shutdown_task])
    }
}

fn daemon_event_stream() -> impl futures_util::Stream<Item = Message> {
    iced::stream::channel(64, async move |mut output| {
        use futures_util::SinkExt;

        let Some(mut channels) = EVENT_STREAMS
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|mut opt| opt.take())
        else {
            std::future::pending::<()>().await;
            return;
        };

        loop {
            tokio::select! {
                Some(ev) = channels.tray_rx.recv() => {
                    if output.send(Message::TrayEvent(ev)).await.is_err() {
                        break;
                    }
                }
                Some(()) = channels.wake_rx.recv() => {
                    if output.send(Message::InstanceWoken).await.is_err() {
                        break;
                    }
                }
                Some(ev) = channels.received_rx.recv() => {
                    if output.send(Message::FileReceived(ev)).await.is_err() {
                        break;
                    }
                }
                Ok(ev) = channels.state_rx.recv() => {
                    if output.send(Message::StateBroadcast(ev)).await.is_err() {
                        break;
                    }
                }
                else => break,
            }
        }
    })
}

fn build_window_icon() -> Option<window::Icon> {
    let (rgba, w, h) = crate::icon::tray_icon_rgba();
    window::icon::from_rgba(rgba, w, h).ok()
}

fn platform_window_settings(is_flyout: bool) -> window::settings::PlatformSpecific {
    #[cfg(target_os = "windows")]
    {
        window::settings::PlatformSpecific {
            drag_and_drop: is_flyout,
            skip_taskbar: true,
            undecorated_shadow: false,
            corner_preference: window::settings::platform::CornerPreference::Round,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = is_flyout;
        window::settings::PlatformSpecific::default()
    }
}

/// 调用操作系统原生窗口合成器附加真实毛玻璃背景（Windows Acrylic/Mica、macOS Vibrancy）。
fn apply_native_frosted_glass(win: &dyn window::Window, is_flyout: bool) {
    #[cfg(target_os = "windows")]
    {
        if is_flyout {
            // 不可拖拽的置顶上传浮窗优先启用通透浅色 Acrylic 毛玻璃，不支持时回退 Blur
            if window_vibrancy::apply_acrylic(win, Some((246, 250, 255, 192))).is_err() {
                let _ = window_vibrancy::apply_blur(win, Some((246, 250, 255, 204)));
            }
        } else {
            // 可拖动的配置小窗优先使用 Windows 11 浅色 Mica（零拖拽延迟），Win10 回退 Acrylic/Blur
            if window_vibrancy::apply_mica(win, Some(false)).is_err()
                && window_vibrancy::apply_acrylic(win, Some((246, 250, 255, 210))).is_err()
            {
                let _ = window_vibrancy::apply_blur(win, Some((246, 250, 255, 216)));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{NSVisualEffectMaterial, apply_vibrancy};
        let radius = if is_flyout { Some(18.0) } else { None };
        let _ = apply_vibrancy(win, NSVisualEffectMaterial::HudWindow, None, radius);
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (win, is_flyout);
    }
}

/// 计算左键“纯粹上传浮窗”紧贴托盘图标的逻辑像素坐标，并做显示器工作区防裁切修正。
pub fn calculate_upload_box_position(anchor: Option<TrayAnchorRect>) -> Point {
    let (work_left, work_top, work_right, work_bottom, scale) = query_work_area_and_scale(anchor);
    compute_anchored_point(
        anchor,
        work_left,
        work_top,
        work_right,
        work_bottom,
        scale,
        UPLOAD_BOX_WIDTH,
        UPLOAD_BOX_HEIGHT,
        cfg!(target_os = "macos"),
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_anchored_point(
    anchor: Option<TrayAnchorRect>,
    work_left_px: f64,
    work_top_px: f64,
    work_right_px: f64,
    work_bottom_px: f64,
    scale: f64,
    win_w: f32,
    win_h: f32,
    is_macos: bool,
) -> Point {
    let s = scale.max(1.0);
    let wl = work_left_px / s;
    let wt = work_top_px / s;
    let wr = work_right_px / s;
    let wb = work_bottom_px / s;
    let w = f64::from(win_w);
    let h = f64::from(win_h);
    let margin = 10.0;

    let min_x = wl + margin;
    let max_x = (wr - w - margin).max(min_x);
    let min_y = wt + 8.0;
    let max_y = (wb - h - 8.0).max(min_y);

    let Some(rect) = anchor else {
        // 无托盘坐标（如二次启动唤醒且尚未点击托盘）时，锚定至任务栏/菜单栏角落
        let y = if is_macos { min_y } else { max_y };
        return Point::new(max_x as f32, y as f32);
    };

    let cx = (rect.x + rect.width * 0.5) / s;
    let cy = (rect.y + rect.height * 0.5) / s;
    let x = (cx - w * 0.5).clamp(min_x, max_x);

    let mid_y = (wt + wb) * 0.5;
    let y = if is_macos || cy < mid_y { min_y } else { max_y };

    Point::new(x as f32, y as f32)
}

#[cfg(target_os = "windows")]
fn query_work_area_and_scale(anchor: Option<TrayAnchorRect>) -> (f64, f64, f64, f64, f64) {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetDC, GetDeviceCaps, GetMonitorInfoW, LOGPIXELSX, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint, ReleaseDC,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};

    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        let dpi = if !hdc.is_null() {
            let d = GetDeviceCaps(hdc, LOGPIXELSX as i32);
            ReleaseDC(std::ptr::null_mut(), hdc);
            d
        } else {
            96
        };
        let scale = (dpi as f64 / 96.0).max(1.0);

        if let Some(rect) = anchor {
            let pt = POINT {
                x: (rect.x + rect.width * 0.5) as i32,
                y: (rect.y + rect.height * 0.5) as i32,
            };
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_null() {
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut info) != 0 {
                    let r = info.rcWork;
                    return (
                        f64::from(r.left),
                        f64::from(r.top),
                        f64::from(r.right),
                        f64::from(r.bottom),
                        scale,
                    );
                }
            }
        }

        let mut work: RECT = std::mem::zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) != 0 {
            return (
                f64::from(work.left),
                f64::from(work.top),
                f64::from(work.right),
                f64::from(work.bottom),
                scale,
            );
        }

        (0.0, 0.0, 1920.0, 1040.0, scale)
    }
}

#[cfg(target_os = "macos")]
fn query_work_area_and_scale(_anchor: Option<TrayAnchorRect>) -> (f64, f64, f64, f64, f64) {
    use objc2_app_kit::NSScreen;
    use objc2_foundation::MainThreadMarker;

    if let Some(mtm) = MainThreadMarker::new()
        && let Some(screen) = NSScreen::mainScreen(mtm)
    {
        let frame = screen.frame();
        let visible = screen.visibleFrame();
        let scale = screen.backingScaleFactor();
        // macOS Cocoa 坐标系原点在左下角，转换为顶部原点逻辑坐标后再乘 scale 匹配统一换算公式
        let top_bar_height =
            (frame.size.height - (visible.origin.y + visible.size.height)).max(24.0);
        return (
            visible.origin.x * scale,
            top_bar_height * scale,
            (visible.origin.x + visible.size.width) * scale,
            (frame.size.height - visible.origin.y) * scale,
            scale,
        );
    }

    (0.0, 28.0, 1440.0, 900.0, 1.0)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn query_work_area_and_scale(_anchor: Option<TrayAnchorRect>) -> (f64, f64, f64, f64, f64) {
    (0.0, 0.0, 1920.0, 1040.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_upload_box_above_windows_taskbar_and_clamps_right_edge() {
        // 1920×1080 @ 125% (1.25x)，工作区高 1030px，托盘图标在右下角
        let anchor = TrayAnchorRect {
            x: 1760.0,
            y: 1036.0,
            width: 32.0,
            height: 40.0,
        };
        let pos = compute_anchored_point(
            Some(anchor),
            0.0,
            0.0,
            1920.0,
            1030.0,
            1.25,
            UPLOAD_BOX_WIDTH,
            UPLOAD_BOX_HEIGHT,
            false,
        );
        // 逻辑工作区右边界 1536，下边界 824
        assert!(pos.x + UPLOAD_BOX_WIDTH <= 1536.0);
        assert!(pos.y + UPLOAD_BOX_HEIGHT <= 824.0);
        assert!(pos.y > 500.0);
    }

    #[test]
    fn anchors_upload_box_below_macos_menubar() {
        let anchor = TrayAnchorRect {
            x: 2400.0,
            y: 0.0,
            width: 48.0,
            height: 48.0,
        };
        let pos = compute_anchored_point(
            Some(anchor),
            0.0,
            56.0,
            2880.0,
            1800.0,
            2.0,
            UPLOAD_BOX_WIDTH,
            UPLOAD_BOX_HEIGHT,
            true,
        );
        assert!(pos.x + UPLOAD_BOX_WIDTH <= 1440.0);
        assert!((pos.y - 36.0).abs() < 1.0);
    }
}
