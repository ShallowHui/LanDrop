//! Iced Daemon 桌面多窗口状态机、系统级浅色毛玻璃合成、托盘锚点计算、按需窗口销毁与跨提权拖拽支持。

pub mod settings_win;
pub mod theme;
pub mod tray_menu;
pub mod upload_box;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::widget::container;
use iced::{Element, Font, Point, Size, Subscription, Task, Theme, window};
use tokio::sync::{Mutex as AsyncMutex, mpsc};

use crate::config::AppConfig;
use crate::network::list_lan_endpoints;
use crate::notify;
use crate::server::{ServerController, ServerStartOutcome};
use crate::single_instance::SingleInstanceGuard;
use crate::state::{AppState, ReceivedFileEvent, SseEvent, cleanup_part_files};
use crate::tray::{
    TrayAnchorRect, TrayController, TrayUiEvent, copy_text_to_clipboard, open_save_directory,
    open_target_detached,
};
use crate::ui::settings_win::{
    SETTINGS_WIN_HEIGHT, SETTINGS_WIN_WIDTH, SettingsFormState, SettingsMessage, ValidatedSettings,
};
use crate::ui::tray_menu::{MenuPage, TRAY_MENU_WIDTH, TrayMenuMessage, TrayMenuState};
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
static NATIVE_DROP_TX: OnceLock<mpsc::UnboundedSender<Vec<PathBuf>>> = OnceLock::new();

struct EventChannels {
    tray_rx: mpsc::UnboundedReceiver<TrayUiEvent>,
    wake_rx: mpsc::UnboundedReceiver<()>,
    received_rx: mpsc::UnboundedReceiver<ReceivedFileEvent>,
    state_rx: tokio::sync::broadcast::Receiver<SseEvent>,
    native_drop_rx: mpsc::UnboundedReceiver<Vec<PathBuf>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowKind {
    UploadFlyout,
    TrayMenu,
    Settings,
}

/// 启动桌面后台守护模式（启动阶段零窗口分配，关闭窗口彻底销毁释放内存）。
pub fn run_daemon(mut bootstrap: RuntimeBootstrap) -> iced::Result {
    let state_rx = bootstrap.app_state.subscribe_events();
    let (native_drop_tx, native_drop_rx) = mpsc::unbounded_channel();
    let _ = NATIVE_DROP_TX.set(native_drop_tx);

    let channels = EventChannels {
        tray_rx: std::mem::replace(&mut bootstrap.tray_rx, mpsc::unbounded_channel().1),
        wake_rx: std::mem::replace(&mut bootstrap.wake_rx, mpsc::unbounded_channel().1),
        received_rx: std::mem::replace(&mut bootstrap.received_rx, mpsc::unbounded_channel().1),
        state_rx,
        native_drop_rx,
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

// Bug 修复：DWM 隐身首帧显现状态机仅用于 Windows，将其限定为 Windows 条件编译以消除 macOS 无用字段/变体告警。
#[cfg(target_os = "windows")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RevealStage {
    Preparing,
    AwaitingPaint,
    Revealed,
}

/// 保存并应用配置失败时的结构化错误分类（替代易碎的字符串包含匹配）。
#[derive(Debug, Clone)]
enum ApplySettingsError {
    Port(String),
    General(String),
}

#[derive(Debug, Clone)]
enum Message {
    ServerStarted(Result<(u16, bool), String>),
    TrayEvent(TrayUiEvent),
    InstanceWoken,
    FileReceived(ReceivedFileEvent),
    StateBroadcast(SseEvent),
    NativeFilesDropped(Vec<PathBuf>),
    WindowEvent(window::Id, window::Event),
    #[cfg(target_os = "windows")]
    WindowGlassReady(window::Id),
    #[cfg(target_os = "windows")]
    WindowFirstPaint(window::Id),
    EscapePressed(window::Id),
    UploadBox(UploadBoxMessage),
    TrayMenu(TrayMenuMessage),
    FilesPicked(Vec<PathBuf>),
    Settings(SettingsMessage),
    SaveDirPicked(Option<PathBuf>),
    SettingsApplied(Result<AppConfig, ApplySettingsError>),
    ShutdownCompleted,
    #[cfg(target_os = "windows")]
    NoOp,
}

struct UploadWindow {
    id: window::Id,
    state: UploadBoxState,
    #[cfg(target_os = "windows")]
    reveal_stage: RevealStage,
}

struct TrayMenuWindow {
    id: window::Id,
    state: TrayMenuState,
    has_focused: bool,
    opened_at: Instant,
    #[cfg(target_os = "windows")]
    reveal_stage: RevealStage,
}

impl TrayMenuWindow {
    fn is_revealed(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.reveal_stage == RevealStage::Revealed
        }
        #[cfg(not(target_os = "windows"))]
        {
            true
        }
    }
}

struct SettingsWindow {
    id: window::Id,
    form: SettingsFormState,
    #[cfg(target_os = "windows")]
    reveal_stage: RevealStage,
}

struct LanDropDaemon {
    app_state: Arc<AppState>,
    server: Arc<AsyncMutex<Option<ServerController>>>,
    tray: TrayController,
    _single_instance: SingleInstanceGuard,
    upload_win: Option<UploadWindow>,
    tray_menu_win: Option<TrayMenuWindow>,
    settings_win: Option<SettingsWindow>,
    last_anchor: Option<TrayAnchorRect>,
    last_menu_unfocused_at: Option<Instant>,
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
            tray_menu_win: None,
            settings_win: None,
            last_anchor: None,
            last_menu_unfocused_at: None,
            quitting: false,
        };

        (daemon, start_server_task)
    }

    fn title(&self, window_id: window::Id) -> String {
        if self.upload_win.as_ref().is_some_and(|w| w.id == window_id) {
            return "LanDrop · 共享文件".to_owned();
        }
        if self
            .tray_menu_win
            .as_ref()
            .is_some_and(|w| w.id == window_id)
        {
            return "LanDrop · 菜单".to_owned();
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
        let ui_sub = iced::event::listen_with(|event, _status, id| match event {
            iced::Event::Window(win_evt) => Some(Message::WindowEvent(id, win_evt)),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) => Some(Message::EscapePressed(id)),
            _ => None,
        });
        let bridge_sub = Subscription::run(daemon_event_stream);

        #[cfg(target_os = "windows")]
        if self.has_window_awaiting_paint() {
            // Bug 修复：`iced::event::listen_with` 内部会显式丢弃 `window::Event::RedrawRequested`，
            // 若在 `listen_with` 中等待首帧绘制会导致窗口永远停在 `DWMWA_CLOAK = 1` 隐身态（点击托盘无画面）。
            // 仅在窗口处于 `AwaitingPaint` 的单个首帧期间短暂订阅 `listen_raw`，首帧落盘显现后立即退订，保持零常态开销。
            let paint_sub = iced::event::listen_raw(|event, _status, id| match event {
                iced::Event::Window(window::Event::RedrawRequested(_)) => {
                    Some(Message::WindowFirstPaint(id))
                }
                _ => None,
            });
            return Subscription::batch([ui_sub, bridge_sub, paint_sub]);
        }

        Subscription::batch([ui_sub, bridge_sub])
    }

    #[cfg(target_os = "windows")]
    fn has_window_awaiting_paint(&self) -> bool {
        self.upload_win
            .as_ref()
            .is_some_and(|w| w.reveal_stage == RevealStage::AwaitingPaint)
            || self
                .tray_menu_win
                .as_ref()
                .is_some_and(|w| w.reveal_stage == RevealStage::AwaitingPaint)
            || self
                .settings_win
                .as_ref()
                .is_some_and(|w| w.reveal_stage == RevealStage::AwaitingPaint)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ServerStarted(Ok((actual_port, port_fallback))) => {
                self.tray.refresh_tooltip();
                if port_fallback {
                    notify::notify_port_fallback(self.app_state.config().port, actual_port);
                }
                Task::none()
            }
            Message::ServerStarted(Err(_)) => Task::none(),

            Message::TrayEvent(event) => self.handle_tray_event(event),

            Message::InstanceWoken => {
                let close_menu = self.close_tray_menu_window();
                let anchor = self.tray.anchor_rect().or(self.last_anchor);
                let focus_or_open = if let Some(win) = &self.upload_win {
                    window::gain_focus(win.id)
                } else {
                    self.open_upload_window(anchor)
                };
                Task::batch([close_menu, focus_or_open])
            }

            Message::FileReceived(ev) => {
                if self.app_state.config().notify_on_receive {
                    notify::notify_file_received(&ev.saved_name, ev.size, &ev.save_dir);
                }
                Task::none()
            }

            Message::StateBroadcast(SseEvent::FilesUpdated) => {
                self.tray.refresh_tooltip();
                if self.tray_menu_win.is_some() {
                    return self.sync_tray_menu_data();
                }
                Task::none()
            }
            Message::StateBroadcast(SseEvent::ConfigUpdated | SseEvent::AuthChanged) => {
                self.tray.refresh_tooltip();
                Task::none()
            }

            Message::NativeFilesDropped(paths) => {
                if !paths.is_empty() {
                    let res = self.app_state.add_shared_paths(&paths);
                    if let Some(win) = &mut self.upload_win {
                        win.state.is_drag_hover = false;
                        win.state.record_add_result(&res, false);
                    }
                    self.tray.refresh_tooltip();
                }
                Task::none()
            }

            Message::WindowEvent(id, event) => self.handle_window_event(id, event),

            #[cfg(target_os = "windows")]
            Message::WindowGlassReady(id) => {
                // Bug 修复：待 DWM 毛玻璃配置、WS_SYSMENU 剥离与隐身态前景激活全部完成后，
                // 置入 AwaitingPaint 并短暂激活 listen_raw 监听下一帧 RedrawRequested/present()，
                // 同时附加 50ms 兜底定时器，确保任何环境下窗口都绝不会滞留在隐身态。
                let transitioned = if let Some(win) = &mut self.upload_win
                    && win.id == id
                    && win.reveal_stage == RevealStage::Preparing
                {
                    win.reveal_stage = RevealStage::AwaitingPaint;
                    true
                } else if let Some(win) = &mut self.tray_menu_win
                    && win.id == id
                    && win.reveal_stage == RevealStage::Preparing
                {
                    win.reveal_stage = RevealStage::AwaitingPaint;
                    true
                } else if let Some(win) = &mut self.settings_win
                    && win.id == id
                    && win.reveal_stage == RevealStage::Preparing
                {
                    win.reveal_stage = RevealStage::AwaitingPaint;
                    true
                } else {
                    false
                };

                if transitioned {
                    Task::perform(tokio::time::sleep(Duration::from_millis(50)), move |()| {
                        Message::WindowFirstPaint(id)
                    })
                } else {
                    Task::none()
                }
            }

            #[cfg(target_os = "windows")]
            Message::WindowFirstPaint(id) => self.reveal_window_if_awaiting_paint(id),

            Message::EscapePressed(id) => {
                // 严格遵守：仅毛玻璃右键菜单响应 Esc 关闭，左键上传浮窗绝不响应 Esc
                if self.tray_menu_win.as_ref().is_some_and(|w| w.id == id) {
                    self.close_tray_menu_window()
                } else {
                    Task::none()
                }
            }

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

            Message::TrayMenu(msg) => self.handle_tray_menu_message(msg),

            Message::FilesPicked(paths) => {
                if !paths.is_empty() {
                    let res = self.app_state.add_shared_paths(&paths);
                    if let Some(win) = &mut self.upload_win {
                        win.state.record_add_result(&res, false);
                    }
                    self.tray.refresh_tooltip();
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
                self.tray.refresh_tooltip();
                self.close_settings_window()
            }
            Message::SettingsApplied(Err(err)) => {
                if let Some(win) = &mut self.settings_win {
                    win.form.saving = false;
                    match err {
                        ApplySettingsError::Port(msg) => win.form.port_error = Some(msg),
                        ApplySettingsError::General(msg) => win.form.general_error = Some(msg),
                    }
                }
                Task::none()
            }

            Message::ShutdownCompleted => iced::exit(),
            #[cfg(target_os = "windows")]
            Message::NoOp => Task::none(),
        }
    }

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        if let Some(win) = &self.upload_win
            && win.id == window_id
        {
            return win.state.view().map(Message::UploadBox);
        }
        if let Some(win) = &self.tray_menu_win
            && win.id == window_id
        {
            return win.state.view().map(Message::TrayMenu);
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
                self.last_menu_unfocused_at = None;
                let close_menu = self.close_tray_menu_window();
                let toggle_upload = if self.upload_win.is_some() {
                    self.close_upload_window()
                } else {
                    self.open_upload_window(Some(anchor))
                };
                Task::batch([close_menu, toggle_upload])
            }
            TrayUiEvent::RightClick { anchor } => {
                self.last_anchor = Some(anchor);
                // Bug 修复：不绑定阻塞式 Win32 HMENU，右键托盘时立即在同一事件循环帧内关闭上传浮窗并切换自绘毛玻璃菜单
                let close_upload = self.close_upload_window();

                // 若菜单刚因点击托盘图标失焦而关闭（250ms 内），本次右键视为“收起菜单”而不再立刻重开
                if self.tray_menu_win.is_none()
                    && self
                        .last_menu_unfocused_at
                        .take()
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
                {
                    return close_upload;
                }

                let toggle_menu = if self.tray_menu_win.is_some() {
                    self.close_tray_menu_window()
                } else {
                    self.open_tray_menu_window(Some(anchor))
                };
                Task::batch([close_upload, toggle_menu])
            }
        }
    }

    fn handle_tray_menu_message(&mut self, msg: TrayMenuMessage) -> Task<Message> {
        match msg {
            TrayMenuMessage::CopyAddress(url) => {
                let _ = copy_text_to_clipboard(&url);
                self.close_tray_menu_window()
            }
            TrayMenuMessage::OpenAddressesPage => {
                if let Some(win) = &mut self.tray_menu_win {
                    win.state.page = MenuPage::Addresses;
                }
                self.resize_and_anchor_tray_menu()
            }
            TrayMenuMessage::OpenSharedPage => {
                if let Some(win) = &mut self.tray_menu_win {
                    win.state.shared_files = self.app_state.list_shared_files_pruned();
                    win.state.page = MenuPage::SharedFiles;
                }
                self.resize_and_anchor_tray_menu()
            }
            TrayMenuMessage::BackToMain => {
                if let Some(win) = &mut self.tray_menu_win {
                    win.state.page = MenuPage::Main;
                }
                self.resize_and_anchor_tray_menu()
            }
            TrayMenuMessage::OpenInBrowser => {
                let port = self.app_state.active_port();
                open_target_detached(format!("http://127.0.0.1:{port}"));
                self.close_tray_menu_window()
            }
            TrayMenuMessage::OpenSaveDir => {
                let dir = self.app_state.config().save_dir;
                open_save_directory(&dir);
                self.close_tray_menu_window()
            }
            TrayMenuMessage::UnshareFile(id) => {
                let _ = self.app_state.remove_shared_file(&id);
                if let Some(win) = &mut self.upload_win {
                    win.state.clear_feedback();
                }
                self.tray.refresh_tooltip();
                self.sync_tray_menu_data()
            }
            TrayMenuMessage::ClearAllShared => {
                let _ = self.app_state.clear_shared_files();
                if let Some(win) = &mut self.upload_win {
                    win.state.clear_feedback();
                }
                self.tray.refresh_tooltip();
                self.close_tray_menu_window()
            }
            TrayMenuMessage::OpenSettings => {
                let close_menu = self.close_tray_menu_window();
                let open_settings = self.open_settings_window();
                Task::batch([close_menu, open_settings])
            }
            TrayMenuMessage::QuitApp => self.begin_graceful_quit(),
        }
    }

    #[cfg(target_os = "windows")]
    fn reveal_window_if_awaiting_paint(&mut self, id: window::Id) -> Task<Message> {
        if let Some(win) = &mut self.upload_win
            && win.id == id
            && win.reveal_stage == RevealStage::AwaitingPaint
        {
            win.reveal_stage = RevealStage::Revealed;
            return window::run(id, |w| reveal_windows_window(w, WindowKind::UploadFlyout))
                .map(|()| Message::NoOp);
        }
        if let Some(win) = &mut self.tray_menu_win
            && win.id == id
            && win.reveal_stage == RevealStage::AwaitingPaint
        {
            win.reveal_stage = RevealStage::Revealed;
            win.opened_at = Instant::now();
            return window::run(id, |w| reveal_windows_window(w, WindowKind::TrayMenu))
                .map(|()| Message::NoOp);
        }
        if let Some(win) = &mut self.settings_win
            && win.id == id
            && win.reveal_stage == RevealStage::AwaitingPaint
        {
            win.reveal_stage = RevealStage::Revealed;
            return window::run(id, |w| reveal_windows_window(w, WindowKind::Settings))
                .map(|()| Message::NoOp);
        }
        Task::none()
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
                    self.tray.refresh_tooltip();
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

        // 浅色毛玻璃右键菜单：点击菜单外部失焦即自动销毁关闭
        if let Some(win) = &mut self.tray_menu_win
            && win.id == id
        {
            return match event {
                window::Event::Focused => {
                    win.has_focused = true;
                    Task::none()
                }
                window::Event::Unfocused => {
                    // 仅在窗口已正式显现后才响应失焦关闭，防止隐身配置毛玻璃/聚焦过渡期间误关菜单
                    if win.is_revealed()
                        && (win.has_focused
                            || win.opened_at.elapsed() >= Duration::from_millis(160))
                    {
                        self.last_menu_unfocused_at = Some(Instant::now());
                        self.close_tray_menu_window()
                    } else {
                        Task::none()
                    }
                }
                window::Event::CloseRequested => self.close_tray_menu_window(),
                window::Event::Closed => {
                    self.tray_menu_win = None;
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
                win.form.port_edited = true;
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
                let Some(ValidatedSettings {
                    config: candidate,
                    should_restart_port,
                }) = win.form.validate_and_build()
                else {
                    return Task::none();
                };
                win.form.saving = true;

                let server = Arc::clone(&self.server);
                let previous_cfg = self.app_state.config();
                Task::perform(
                    async move {
                        // Bug 修复：先将新配置原子持久化至磁盘（失败零副作用，不惊动运行中服务）；
                        // 若随后端口热重启失败（如端口已被占用），立即将磁盘配置回滚至旧配置，
                        // 彻底杜绝“端口已切换但写配置失败”造成内存、磁盘与实际监听端口三者不一致。
                        candidate
                            .save()
                            .map_err(|err| ApplySettingsError::General(err.to_string()))?;

                        if should_restart_port {
                            let mut guard = server.lock().await;
                            if let Some(ctrl) = guard.as_mut()
                                && let Err(port_err) = ctrl.restart_on_port(candidate.port).await
                            {
                                let _ = previous_cfg.save();
                                return Err(ApplySettingsError::Port(port_err));
                            }
                        }

                        Ok(candidate)
                    },
                    Message::SettingsApplied,
                )
            }
        }
    }

    fn open_upload_window(&mut self, anchor: Option<TrayAnchorRect>) -> Task<Message> {
        let position = calculate_anchored_position(anchor, UPLOAD_BOX_WIDTH, UPLOAD_BOX_HEIGHT);

        let settings = window::Settings {
            size: Size::new(UPLOAD_BOX_WIDTH, UPLOAD_BOX_HEIGHT),
            position: window::Position::Specific(position),
            // Bug 修复：先以隐藏态创建窗口，待 DWM 毛玻璃、样式清理与首帧同步就绪后再一次性显现，
            // 彻底消除打开瞬间的无毛玻璃闪屏延迟。
            visible: false,
            resizable: false,
            // Bug 修复：无边框弹窗禁用系统最小化/关闭按钮样式，防止 DWM 在右上角绘制透明“— □ ×”残影
            minimizable: false,
            closeable: false,
            decorations: false,
            // Bug 修复：Windows 下禁用 winit 的 `transparent: true`（该选项会调用旧版空区域
            // `DwmEnableBlurBehindWindow`，直接屏蔽 Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE` 毛玻璃），
            // 改由 `DwmExtendFrameIntoClientArea(-1)` + `DWMSBT_TRANSIENTWINDOW` 实现原生实时 Acrylic；
            // macOS 仍保持 `transparent: true` 以透出 `NSVisualEffectView`。
            transparent: cfg!(not(target_os = "windows")),
            // Bug 修复：关闭 winit 默认 blur 避免与 window_vibrancy DWM 系统毛玻璃叠加冲突
            blur: false,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            // 无边框且跳过任务栏的上传浮窗不展示系统窗口图标，跳过图标创建以加快弹出响应
            icon: None,
            platform_specific: platform_window_settings(WindowKind::UploadFlyout),
            ..window::Settings::default()
        };

        let (id, open_task) = window::open(settings);
        self.upload_win = Some(UploadWindow {
            id,
            state: UploadBoxState::new(),
            #[cfg(target_os = "windows")]
            reveal_stage: RevealStage::Preparing,
        });

        setup_and_reveal_glass_window(open_task, WindowKind::UploadFlyout)
    }

    fn close_upload_window(&mut self) -> Task<Message> {
        if let Some(win) = self.upload_win.take() {
            window::close(win.id)
        } else {
            Task::none()
        }
    }

    fn open_tray_menu_window(&mut self, anchor: Option<TrayAnchorRect>) -> Task<Message> {
        let port = self.app_state.active_port();
        let endpoints = list_lan_endpoints();
        let shared_files = self.app_state.list_shared_files_pruned();
        // Bug 修复：复用本次刚查得的物理网卡列表刷新 Tooltip，避免弹出右键菜单前重复调用系统网卡枚举。
        self.tray.refresh_tooltip_with_endpoints(&endpoints);

        let state = TrayMenuState::new(port, endpoints, shared_files);
        let height = state.preferred_height();
        let position = calculate_anchored_position(anchor, TRAY_MENU_WIDTH, height);

        let settings = window::Settings {
            size: Size::new(TRAY_MENU_WIDTH, height),
            position: window::Position::Specific(position),
            visible: false,
            resizable: false,
            minimizable: false,
            closeable: false,
            decorations: false,
            transparent: cfg!(not(target_os = "windows")),
            blur: false,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            // 无边框且跳过任务栏的右键菜单不展示系统窗口图标，跳过图标创建以加快弹出响应
            icon: None,
            platform_specific: platform_window_settings(WindowKind::TrayMenu),
            ..window::Settings::default()
        };

        let (id, open_task) = window::open(settings);
        self.tray_menu_win = Some(TrayMenuWindow {
            id,
            state,
            has_focused: false,
            opened_at: Instant::now(),
            #[cfg(target_os = "windows")]
            reveal_stage: RevealStage::Preparing,
        });

        setup_and_reveal_glass_window(open_task, WindowKind::TrayMenu)
    }

    fn close_tray_menu_window(&mut self) -> Task<Message> {
        if let Some(win) = self.tray_menu_win.take() {
            window::close(win.id)
        } else {
            Task::none()
        }
    }

    fn sync_tray_menu_data(&mut self) -> Task<Message> {
        if let Some(win) = &mut self.tray_menu_win {
            win.state.port = self.app_state.active_port();
            win.state.shared_files = self.app_state.list_shared_files_pruned();
            self.resize_and_anchor_tray_menu()
        } else {
            Task::none()
        }
    }

    fn resize_and_anchor_tray_menu(&mut self) -> Task<Message> {
        let Some(win) = &self.tray_menu_win else {
            return Task::none();
        };
        let id = win.id;
        let new_h = win.state.preferred_height();
        let anchor = self.last_anchor.or_else(|| self.tray.anchor_rect());
        let new_pos = calculate_anchored_position(anchor, TRAY_MENU_WIDTH, new_h);
        Task::batch([
            window::resize(id, Size::new(TRAY_MENU_WIDTH, new_h)),
            window::move_to(id, new_pos),
        ])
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
            visible: false,
            resizable: false,
            minimizable: false,
            decorations: true,
            transparent: cfg!(not(target_os = "windows")),
            blur: false,
            level: window::Level::Normal,
            exit_on_close_request: false,
            icon: build_window_icon(),
            platform_specific: platform_window_settings(WindowKind::Settings),
            ..window::Settings::default()
        };

        let (id, open_task) = window::open(settings);
        self.settings_win = Some(SettingsWindow {
            id,
            form,
            #[cfg(target_os = "windows")]
            reveal_stage: RevealStage::Preparing,
        });

        setup_and_reveal_glass_window(open_task, WindowKind::Settings)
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
        let close_menu = self.close_tray_menu_window();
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

        Task::batch([close_upload, close_menu, close_settings, shutdown_task])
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
                Some(paths) = channels.native_drop_rx.recv() => {
                    if output.send(Message::NativeFilesDropped(paths)).await.is_err() {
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

fn platform_window_settings(kind: WindowKind) -> window::settings::PlatformSpecific {
    #[cfg(target_os = "windows")]
    {
        window::settings::PlatformSpecific {
            drag_and_drop: matches!(kind, WindowKind::UploadFlyout),
            skip_taskbar: true,
            // Bug 修复：关闭 winit 的 `undecorated_shadow` hack（它会在 WM_NCCALCSIZE 中保留 1px 顶部非客户区，
            // 叠加 `DwmExtendFrameIntoClientArea(-1)` 后会触发 DWM 在无边框浮窗右上角绘制原生“— □ ×”按钮残影）；
            // 原生硬件投影与 8px 圆角已由 `DwmExtendFrameIntoClientArea(-1)` 与 `CornerPreference::Round` 直接提供。
            undecorated_shadow: false,
            corner_preference: window::settings::platform::CornerPreference::Round,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = kind;
        window::settings::PlatformSpecific::default()
    }
}

/// 零闪屏毛玻璃窗口初始化与显现管线：
/// - Windows：
///   1. 窗口以 `visible: false` 创建后，先在隐藏态挂好 `DWMWA_CLOAK = 1`、扩展玻璃帧、圆角/边框、
///      禁用弹窗 DWM 淡入过渡动画并提前绑定系统 Acrylic/Mica 材质（早于 ShowWindow，避免延迟重合成）；
///   2. 在隐身态调用 `set_mode(Windowed)` 完成 winit 样式同步，随即剥离 `WS_SYSMENU` 残影、安装子类钩子，
///      并在**解除隐身前**就完成弹窗的前景激活（`SetForegroundWindow` + `gain_focus`），彻底消除右键菜单
///      此前先以失焦灰底弹出、等后续 `gain_focus` 才切入实时毛玻璃的延迟；
///   3. 发出 `WindowGlassReady`，待 `tiny-skia` 首帧 `RedrawRequested/present()` 真正落入 HWND 缓冲后，
///      发送 `WM_NCACTIVATE(1)` + 单次 `DwmFlush()` + `DWMWA_CLOAK = 0` 原子显现。
/// - macOS：`visible: false` -> 挂载 `NSVisualEffectView` -> `set_mode(Windowed)` 一次性显现。
fn setup_and_reveal_glass_window(open_task: Task<window::Id>, kind: WindowKind) -> Task<Message> {
    let is_popup = matches!(kind, WindowKind::UploadFlyout | WindowKind::TrayMenu);

    #[cfg(target_os = "windows")]
    {
        open_task.then(move |opened_id| {
            window::run(opened_id, move |win| {
                prepare_windows_glass_before_show(win, kind);
            })
            .then(move |()| {
                window::set_mode(opened_id, window::Mode::Windowed)
                    .chain(window::run(opened_id, move |win| {
                        finalize_windows_glass_after_show(win, kind);
                        if kind == WindowKind::UploadFlyout {
                            install_windows_file_drop_support(win);
                        }
                    }))
                    .then(move |()| {
                        if is_popup {
                            window::gain_focus(opened_id)
                                .chain(Task::done(Message::WindowGlassReady(opened_id)))
                        } else {
                            Task::done(Message::WindowGlassReady(opened_id))
                        }
                    })
            })
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        open_task.then(move |opened_id| {
            window::run(opened_id, move |win| {
                apply_native_frosted_glass(win, kind);
            })
            .then(move |()| {
                let show = window::set_mode(opened_id, window::Mode::Windowed);
                if is_popup {
                    show.chain(window::gain_focus(opened_id))
                } else {
                    show
                }
            })
        })
    }
}

/// Windows 阶段 1（早于 `ShowWindow`）：设置 `DWMWA_CLOAK = 1` 并在隐藏态提前挂载全部 DWM 浅色毛玻璃属性，
/// 避免 `ShowWindow` 之后才切换 `DWMWA_SYSTEMBACKDROP_TYPE` 造成 DWM 异步重合成延迟。
#[cfg(target_os = "windows")]
fn prepare_windows_glass_before_show(win: &dyn window::Window, kind: WindowKind) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWM_BB_ENABLE, DWM_BLURBEHIND, DWMWA_BORDER_COLOR, DWMWA_CLOAK,
        DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmEnableBlurBehindWindow,
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::UI::Controls::MARGINS;

    let is_popup = matches!(kind, WindowKind::UploadFlyout | WindowKind::TrayMenu);
    if let Some(hwnd) = extract_win32_hwnd(win) {
        unsafe {
            // 先在 DWM 合成层隐身，避免后续 ShowWindow 与样式更新过程暴露未就绪窗口
            let cloaked: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CLOAK as u32,
                (&cloaked as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );

            // Bug 修复：显式确保旧版 `DwmEnableBlurBehindWindow` 处于关闭态，杜绝其与 Windows 11
            // `DWMWA_SYSTEMBACKDROP_TYPE`（Acrylic / Mica）互相屏蔽导致失去模糊。
            let disable_legacy_blur = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE,
                fEnable: 0,
                hRgnBlur: std::ptr::null_mut(),
                fTransitionOnMaximized: 0,
            };
            let _ = DwmEnableBlurBehindWindow(hwnd, &disable_legacy_blur);

            // 扩展 DWM 玻璃帧至整个客户区（MARGINS = -1），使 Windows 11 Acrylic/Mica 与 Win10 模糊铺满客户区并自带原生投影。
            let full_margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &full_margins);

            // 强制浅色 DWM 模式（DWMWA_USE_IMMERSIVE_DARK_MODE = 0），防止深色系统下窗框呈黑灰暗色。
            let light_mode: u32 = 0;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&light_mode as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );

            if is_popup {
                // Bug 修复：禁用弹窗的 DWM 打开/关闭过渡动画，杜绝 ShowWindow 期间启动的淡入插值
                // 延迟毛玻璃材质完全显现，使托盘右键菜单与上传浮窗弹出干脆利落。
                let disable_transitions: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                    (&disable_transitions as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );

                let round = DWMWCP_ROUND;
                let corner_hr = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&round as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
                // 运行时探测是否支持 Windows 11 硬件圆角（Win10 返回非 0），同步通知主题层调整容器圆角与外边框
                theme::set_windows_rounded_corners_supported(corner_hr == 0);

                // COLORREF (0x00BBGGRR) -> 清透冷冰蓝玻璃外描边 #B8CCE6，纯白背景下依然轮廓清晰
                let border_bgr: u32 = 0x00E6_CCB8;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR as u32,
                    (&border_bgr as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }

    // Bug 修复：Windows 11 (24H2/26H2) 必须使用官方 `DWMWA_SYSTEMBACKDROP_TYPE`（`DWMSBT_TRANSIENTWINDOW`
    // 桌面 Acrylic / `DWMSBT_MAINWINDOW` Mica）；Windows 10 下弹窗自动回退为 SWCA Acrylic（固定不拖动无卡顿），
    // 设置窗支持拖动则直接回退为 `apply_blur` 规避 Win10 SWCA Acrylic 拖动掉帧。
    match kind {
        WindowKind::UploadFlyout | WindowKind::TrayMenu => {
            if window_vibrancy::apply_acrylic(win, Some((242, 248, 255, 132))).is_err() {
                let _ = window_vibrancy::apply_blur(win, Some((242, 248, 255, 148)));
            }
        }
        WindowKind::Settings => {
            if window_vibrancy::apply_mica(win, Some(false)).is_err() {
                let _ = window_vibrancy::apply_blur(win, Some((244, 249, 255, 168)));
            }
        }
    }
}

/// Windows 阶段 2（`set_mode(Windowed)` 之后、仍处于 `DWMWA_CLOAK = 1`）：
/// 清理 winit 覆写的 `WS_SYSMENU` 标题栏按钮样式位、挂载失焦保活子类，并提前在隐身态激活弹窗前景焦点。
#[cfg(target_os = "windows")]
fn finalize_windows_glass_after_show(win: &dyn window::Window, kind: WindowKind) {
    use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SetForegroundWindow, SetWindowLongW, SetWindowPos, WS_MAXIMIZEBOX,
        WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };

    let Some(hwnd) = extract_win32_hwnd(win) else {
        return;
    };
    let is_popup = matches!(kind, WindowKind::UploadFlyout | WindowKind::TrayMenu);

    unsafe {
        // Bug 修复：winit 对无边框顶层窗口在 set_visible(true) 时仍会写入 `WS_SYSMENU`，在扩展 DWM 玻璃帧后
        // 会令 Windows 11 在右上角绘制淡色原生“最小化/最大化/关闭”按钮残影；此处剥离系统菜单与按钮样式位
        // （保留 `WS_CAPTION` 以维持 DWM 圆角、投影与 Acrylic 支持）并刷新非客户区帧。
        if is_popup {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let cleaned = style & !(WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME);
            if cleaned != style {
                let _ = SetWindowLongW(hwnd, GWL_STYLE, cleaned as i32);
                let _ = SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }

        // 上传浮窗与设置窗失焦后仍需停留在屏幕上，拦截 `WM_NCACTIVATE` 恒以激活态转发以保持 DWM 毛玻璃在线；
        // 右键菜单依赖失焦自动销毁，无需拦截其 `WM_NCACTIVATE`。
        if matches!(kind, WindowKind::UploadFlyout | WindowKind::Settings) {
            install_windows_keep_active_frame_subclass(hwnd);
        }

        // Bug 修复：弹窗在仍处于 DWM 隐身态时先尝试直接获取前景焦点（托盘点击天然享有前景授权），
        // 既可跳过 winit `focus_window` 里的 `SendInput(Alt)` 绕行，又确保右键菜单在解除隐身前即切入
        // 激活态实时 Acrylic 毛玻璃，消除“先灰底、后毛玻璃”的延迟。
        if is_popup {
            let _ = SetForegroundWindow(hwnd);
        }

        let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

/// Windows 阶段 3（首帧 `RedrawRequested/present()` 完成后）：
/// 对全部窗口（含右键菜单）确认 `WM_NCACTIVATE(1)` 与单次 `DwmFlush()` 后原子解除隐身，实现零延迟首帧毛玻璃。
#[cfg(target_os = "windows")]
fn reveal_windows_window(win: &dyn window::Window, kind: WindowKind) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmFlush, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SendMessageW, SetForegroundWindow, WM_NCACTIVATE,
    };

    let Some(hwnd) = extract_win32_hwnd(win) else {
        return;
    };
    let is_popup = matches!(kind, WindowKind::UploadFlyout | WindowKind::TrayMenu);

    unsafe {
        // Bug 修复：此前仅对上传浮窗与设置窗在解除隐身前发送 `WM_NCACTIVATE(1)`，遗漏了右键菜单，
        // 导致右键菜单先以未激活纯灰底显现、延迟 1~2 帧后才随 `gain_focus` 切入实时 Acrylic。
        // 统一在 `DwmFlush` 与解除隐身前确认激活态，winit 对 `Focused` 同时校验 `WM_SETFOCUS`，
        // 因此不会伪造右键菜单聚焦状态，也不影响点击菜单外部失焦自动关闭。
        let _ = SendMessageW(hwnd, WM_NCACTIVATE, 1, 0);
        let _ = DwmFlush();

        let uncloak: u32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK as u32,
            (&uncloak as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        if is_popup && GetForegroundWindow() != hwnd {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// 非 Windows 平台附加原生浅色毛玻璃背景（macOS `NSVisualEffectView`）。
#[cfg(not(target_os = "windows"))]
fn apply_native_frosted_glass(win: &dyn window::Window, kind: WindowKind) {
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{NSVisualEffectMaterial, NSVisualEffectState, apply_vibrancy};
        let radius = match kind {
            WindowKind::UploadFlyout => Some(16.0),
            WindowKind::TrayMenu => Some(13.0),
            WindowKind::Settings => None,
        };
        // 显式指定 NSVisualEffectState::Active，确保 macOS 下窗口失焦时同样始终维持毛玻璃质感
        let _ = apply_vibrancy(
            win,
            NSVisualEffectMaterial::HudWindow,
            Some(NSVisualEffectState::Active),
            radius,
        );
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (win, kind);
    }
}

/// 拦截 `WM_NCACTIVATE` 并恒以激活态 (`wParam = 1`) 转发，防止上传浮窗与设置窗在失焦时被 Windows 11 DWM
/// 关闭 `DWMSBT_TRANSIENTWINDOW` / `DWMSBT_MAINWINDOW` 实时毛玻璃并退化为死灰底色。
/// 注：`WM_KILLFOCUS` / `WM_SETFOCUS` 仍正常送达 winit，不影响输入框光标失焦与外部窗口焦点切换。
#[cfg(target_os = "windows")]
fn install_windows_keep_active_frame_subclass(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_NCACTIVATE, WM_NCDESTROY};

    const KEEP_ACTIVE_SUBCLASS_ID: usize = 0x4C44_4143; // "LDAC"

    unsafe extern "system" fn keep_active_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        _ref_data: usize,
    ) -> LRESULT {
        if msg == WM_NCACTIVATE {
            return unsafe { DefSubclassProc(hwnd, msg, 1, lparam) };
        }
        if msg == WM_NCDESTROY {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(keep_active_subclass_proc), uid_subclass);
            }
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    unsafe {
        let _ = SetWindowSubclass(
            hwnd,
            Some(keep_active_subclass_proc),
            KEEP_ACTIVE_SUBCLASS_ID,
            0,
        );
    }
}

/// Windows 上传浮窗拖拽加固：
/// - 放行 UIPI 拖拽消息（`WM_DROPFILES` / `WM_COPYDATA` / `WM_COPYGLOBALDATA`）；
/// - 挂载轻量级 `WM_DROPFILES` 窗口子类回调直达 `LanDropDaemon`；
/// - 若当前进程处于管理员提权态（如由旧安装器或管理员终端启动），自动撤销会被 UIPI 硬拦截的
///   OLE `IDropTarget` 并启用 `DragAcceptFiles`，确保普通资源管理器拖入文件 100% 可用。
#[cfg(target_os = "windows")]
fn install_windows_file_drop_support(win: &dyn window::Window) {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Ole::RevokeDragDrop;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::{
        DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, RemoveWindowSubclass,
        SetWindowSubclass,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ChangeWindowMessageFilterEx, MSGFLT_ALLOW, WM_COPYDATA, WM_DROPFILES, WM_NCDESTROY,
    };

    const WM_COPYGLOBALDATA: u32 = 0x0049;
    const SUBCLASS_ID: usize = 0x4C44_5250; // "LDRP"

    unsafe extern "system" fn drop_files_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        ref_data: usize,
    ) -> LRESULT {
        if msg == WM_DROPFILES {
            let hdrop = wparam as HDROP;
            let count = unsafe { DragQueryFileW(hdrop, u32::MAX, ptr::null_mut(), 0) };
            let mut paths = Vec::with_capacity(count as usize);
            for idx in 0..count {
                let len = unsafe { DragQueryFileW(hdrop, idx, ptr::null_mut(), 0) } as usize;
                if len == 0 {
                    continue;
                }
                let mut wide = vec![0u16; len + 1];
                let copied = unsafe {
                    DragQueryFileW(hdrop, idx, wide.as_mut_ptr(), (len + 1) as u32) as usize
                };
                if copied > 0 {
                    paths.push(PathBuf::from(OsString::from_wide(&wide[..copied])));
                }
            }
            unsafe { DragFinish(hdrop) };

            if !paths.is_empty() && ref_data != 0 {
                let tx = unsafe { &*(ref_data as *const mpsc::UnboundedSender<Vec<PathBuf>>) };
                let _ = tx.send(paths);
            }
            return 0;
        }

        if msg == WM_NCDESTROY {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(drop_files_subclass_proc), uid_subclass);
                if ref_data != 0 {
                    drop(Box::from_raw(
                        ref_data as *mut mpsc::UnboundedSender<Vec<PathBuf>>,
                    ));
                }
            }
        }

        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    fn is_process_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            let _ = CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    let Some(hwnd) = extract_win32_hwnd(win) else {
        return;
    };
    let Some(tx) = NATIVE_DROP_TX.get().cloned() else {
        return;
    };

    unsafe {
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_DROPFILES, MSGFLT_ALLOW, ptr::null_mut());
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, ptr::null_mut());
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYGLOBALDATA, MSGFLT_ALLOW, ptr::null_mut());

        // Bug 修复：当进程处于管理员提权态时，Windows UIPI 会无条件拦截普通资源管理器的 OLE 拖拽；
        // 撤销 OLE IDropTarget 并切换到已放行 UIPI 的 WM_DROPFILES 模式，确保提权环境下亦可顺利拖拽上传。
        if is_process_elevated() {
            let _ = RevokeDragDrop(hwnd);
            DragAcceptFiles(hwnd, 1);
        }

        let boxed = Box::into_raw(Box::new(tx));
        if SetWindowSubclass(
            hwnd,
            Some(drop_files_subclass_proc),
            SUBCLASS_ID,
            boxed as usize,
        ) == 0
        {
            drop(Box::from_raw(boxed));
        }
    }
}

#[cfg(target_os = "windows")]
fn extract_win32_hwnd(win: &dyn window::Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::RawWindowHandle;
    let handle = win.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as windows_sys::Win32::Foundation::HWND),
        _ => None,
    }
}

/// 计算托盘锚定浮窗（上传浮窗 / 毛玻璃右键菜单）的逻辑像素坐标，并做显示器工作区防裁切修正。
pub fn calculate_anchored_position(
    anchor: Option<TrayAnchorRect>,
    win_w: f32,
    win_h: f32,
) -> Point {
    let (work_left, work_top, work_right, work_bottom, scale) = query_work_area_and_scale(anchor);
    compute_anchored_point(
        anchor,
        work_left,
        work_top,
        work_right,
        work_bottom,
        scale,
        win_w,
        win_h,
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

/// macOS 单块显示器的 Cocoa 逻辑几何信息（原点位于主屏左下角，Y 轴向上）。
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy)]
struct MacScreenGeometry {
    frame_x: f64,
    frame_y: f64,
    frame_w: f64,
    frame_h: f64,
    vis_x: f64,
    vis_y: f64,
    vis_w: f64,
    vis_h: f64,
    scale: f64,
}

/// 根据托盘图标锚区从全部 macOS 显示器中匹配目标屏幕，并换算为顶部原点物理像素工作区。
///
/// Bug 修复：此前 macOS 仅取 `NSScreen::mainScreen`（当前键盘焦点所在屏）且假设 `frame.origin.y == 0`，
/// 在多显示器副屏点击菜单栏图标时会错误锚定到主屏或纵向偏移。现按 `NSScreen::screens` 首屏高度统一执行
/// Cocoa -> 顶部原点坐标翻转，与 `tray-icon` / `winit` 多屏坐标系严格一致。
#[cfg(any(target_os = "macos", test))]
fn select_macos_screen_work_area(
    anchor: Option<TrayAnchorRect>,
    screens: &[MacScreenGeometry],
    fallback_idx: usize,
) -> Option<(f64, f64, f64, f64, f64)> {
    let primary_height = screens.first()?.frame_h;

    let selected = anchor
        .and_then(|rect| {
            screens.iter().find(|s| {
                let scale = s.scale.max(1.0);
                let cx = (rect.x + rect.width * 0.5) / scale;
                let cy = (rect.y + rect.height * 0.5) / scale;
                let left = s.frame_x;
                let right = s.frame_x + s.frame_w;
                let top = primary_height - (s.frame_y + s.frame_h);
                let bottom = primary_height - s.frame_y;
                cx >= left && cx <= right && cy >= top && cy <= bottom
            })
        })
        .or_else(|| screens.get(fallback_idx))
        .or_else(|| screens.first())?;

    let scale = selected.scale.max(1.0);
    let work_left = selected.vis_x;
    let work_right = selected.vis_x + selected.vis_w;
    let work_top = primary_height - (selected.vis_y + selected.vis_h);
    let work_bottom = primary_height - selected.vis_y;

    Some((
        work_left * scale,
        work_top * scale,
        work_right * scale,
        work_bottom * scale,
        scale,
    ))
}

#[cfg(target_os = "macos")]
fn query_work_area_and_scale(anchor: Option<TrayAnchorRect>) -> (f64, f64, f64, f64, f64) {
    use objc2_app_kit::NSScreen;
    use objc2_foundation::MainThreadMarker;

    if let Some(mtm) = MainThreadMarker::new() {
        let ns_screens = NSScreen::screens(mtm).to_vec();
        let main_frame = NSScreen::mainScreen(mtm).map(|s| s.frame());
        let mut fallback_idx = 0usize;
        let mut geometries = Vec::with_capacity(ns_screens.len());

        for (idx, screen) in ns_screens.iter().enumerate() {
            let frame = screen.frame();
            let visible = screen.visibleFrame();
            if let Some(mf) = main_frame
                && (frame.origin.x - mf.origin.x).abs() < 0.5
                && (frame.origin.y - mf.origin.y).abs() < 0.5
            {
                fallback_idx = idx;
            }
            geometries.push(MacScreenGeometry {
                frame_x: frame.origin.x,
                frame_y: frame.origin.y,
                frame_w: frame.size.width,
                frame_h: frame.size.height,
                vis_x: visible.origin.x,
                vis_y: visible.origin.y,
                vis_w: visible.size.width,
                vis_h: visible.size.height,
                scale: screen.backingScaleFactor(),
            });
        }

        if let Some(work_area) = select_macos_screen_work_area(anchor, &geometries, fallback_idx) {
            return work_area;
        }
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

    #[test]
    fn selects_secondary_macos_screen_matching_tray_anchor() {
        let screens = [
            // 主屏：1440×900 @2x，菜单栏 28pt
            MacScreenGeometry {
                frame_x: 0.0,
                frame_y: 0.0,
                frame_w: 1440.0,
                frame_h: 900.0,
                vis_x: 0.0,
                vis_y: 0.0,
                vis_w: 1440.0,
                vis_h: 872.0,
                scale: 2.0,
            },
            // 右侧副屏：1920×1080 @1x，相对主屏纵向偏移 -100pt，菜单栏 25pt
            MacScreenGeometry {
                frame_x: 1440.0,
                frame_y: -100.0,
                frame_w: 1920.0,
                frame_h: 1080.0,
                vis_x: 1440.0,
                vis_y: -100.0,
                vis_w: 1920.0,
                vis_h: 1055.0,
                scale: 1.0,
            },
        ];

        // 副屏菜单栏右上角图标（顶部原点坐标：x=3200, y=-80）
        let secondary_anchor = TrayAnchorRect {
            x: 3200.0,
            y: -80.0,
            width: 28.0,
            height: 24.0,
        };
        let (wl, wt, wr, wb, scale) =
            select_macos_screen_work_area(Some(secondary_anchor), &screens, 0)
                .expect("应匹配到右侧副屏");
        assert!((scale - 1.0).abs() < 1e-6);
        assert!((wl - 1440.0).abs() < 1e-6);
        assert!((wr - 3360.0).abs() < 1e-6);
        assert!((wt - (-55.0)).abs() < 1e-6);
        assert!((wb - 1000.0).abs() < 1e-6);

        let pos = compute_anchored_point(
            Some(secondary_anchor),
            wl,
            wt,
            wr,
            wb,
            scale,
            UPLOAD_BOX_WIDTH,
            UPLOAD_BOX_HEIGHT,
            true,
        );
        assert!(pos.x >= 1450.0 && pos.x + UPLOAD_BOX_WIDTH <= 3350.0);
        assert!((pos.y - (-47.0)).abs() < 1.0);
    }
}
