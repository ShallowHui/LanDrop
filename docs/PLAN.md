# LanDrop 实施计划与进度跟踪文档

> **当前状态**：全部阶段已完成并通过自动化测试、Clippy 零警告检查、内存/流式吞吐实测与 Windows NSIS 安装包构建验证  
> **最近更新**：2026-12-26  
> **关联文档**：[产品需求文档](./PRODUCT.md) | [交互原型](../prototype/index.html)

---

## TODO 进度清单

> 标记规范：`[ ]` 待开始 · `[~]` 进行中 · `[x]` 已完成并通过验证 · `[!]` 阻塞（行尾注明原因）

- [x] **阶段 1：仓库与 Rust 跨平台工程基线初始化** —— 初始化 Git 仓库与 `.gitignore`，搭建 `Cargo.toml`（启用 `iced` 纯 `tiny-skia` 软件渲染器与 Release 极致体积/性能优化配置）、`build.rs`（Windows 隐藏控制台与彩色应用图标资源编译）及模块骨架。
- [x] **阶段 2：球形金色魔晶石图标光栅化、多规格图标资产与单实例进程唤醒** —— 实现纯代码测地线多切面球体超采样光栅化生成“球形金色魔晶石”立体发光图标（正球形多面体切面结构 + 内发光核心 + 晶棱星芒），支持导出多尺寸 `.png` / `.ico` / `.icns` 安装包图标资产，实现单实例本地进程锁与环回唤醒指令（二次启动自动唤起已运行实例的左键上传浮窗），并通过单元测试。
- [x] **阶段 3：配置管理、局域网物理 IP 识别与内存共享状态机** —— 实现 5 项配置 TOML 持久化与校验、多网卡物理局域网 IPv4 识别（过滤回环与虚拟网卡）、内存态共享文件注册表（零拷贝原路径登记、自动去重、源文件失效自动剔除、启动与退出 `.part` 残片清理），并通过单元测试。
- [x] **阶段 4：高性能异步 Web 服务核心（鉴权、SSE、流式下载与流式上传）** —— 基于 `tokio` + `axum 0.8` 实现可选密码 Cookie 鉴权与防爆破限流、SSE 实时列表同步、`64 KB` 定长流式下载（原生支持 HTTP `Range`）、`256 KB` 缓冲流式上传（实时单文件大小硬限、`PartFileGuard` 断网残片自动清理、`name (1).ext` 原子递增防覆盖）及端口修改无缝热重启，编写 `oneshot` 集成测试覆盖全部边界。
- [x] **阶段 5：内嵌浅色毛玻璃 Material Design 3 局域网网页端** —— 基于已验证原型构建零框架生产级 `web/` 前端（固定浅色毛玻璃主题、金色魔晶石图标、密码验证页、SSE 实时刷新、五类语义文件图标、XHR 多文件上传队列含实时进度/速率/取消/超限与文件夹拦截），通过 `include_bytes!` 编译期静态内嵌至主程序。
- [x] **阶段 6：系统托盘、自绘浅色毛玻璃右键菜单与可点击系统通知** —— 基于 `tray-icon` 挂载纯金色魔晶石托盘图标（无文字、不绑定阻塞式 Win32 `HMENU`），实现按需浅色毛玻璃自定义右键菜单（复制 `IP:Port` / 多网卡切换、本机浏览器打开、打开接收目录、`正在共享 (N) ▸` 子视图单个取消与一键清空、打开设置、退出），严格实现右键托盘时同一帧即刻关闭上传浮窗、点击菜单外部或按 `Esc` 自动销毁，并基于正式包标识 `com.landrop.app` 实现 Windows / macOS 接收完成原生通知及点击通知直达保存目录。
- [x] **阶段 7：桌面按需原生毛玻璃 UI（左键纯粹上传浮窗 & 统一配置小窗）** —— 基于 `iced::daemon` (`tiny-skia` + `transparent: true`) 配合 `window-vibrancy` 与 Windows 11 浅色 DWM 全幅毛玻璃合成（零软件阴影避免 `tiny-skia` 脏区重绘污染），构建固定浅色毛玻璃桌面小窗：固定锚定托盘旁不可拖动的置顶常驻“纯粹上传浮窗”（`328×228`，不常驻显示总共享计数，支持普通及提权环境多文件拖拽/选择、文件夹友好拦截、忽略 `Esc` 与普通失焦、关闭即销毁释放内存）与分组毛玻璃卡片式“统一配置小窗”（5 项配置校验与热生效）。
- [x] **阶段 8：双平台打包安装体系（Windows NSIS & macOS DMG）与 CI 自动发布** —— 配置 `Packager.toml`、`assets/macos/Info.plist`（含 `LSUIElement` 与局域网权限说明）、多平台打包图标资产、本地一键打包脚本（`scripts/package.ps1` 与 `scripts/package.sh`）以及 `.github/workflows/release.yml` 双平台自动构建发布工作流，在本机实测构建产出 Windows NSIS 标准安装包。
- [x] **阶段 9：全链路安装验收、内存/大文件性能基准验证与交付收尾** —— 完成 `cargo test`、`cargo clippy` 零警告检查、Windows NSIS 安装包实装/通知唤醒/卸载闭环验证，实测后台常驻空闲内存（目标 ~5~10 MB）、小窗销毁内存回收与大文件流式传输内存恒定性，同步核对全部项目文档。

---

## 1. 工程目录与模块职责规划

遵循单一职责与高内聚低耦合原则，项目代码与打包配置按分层架构组织：

```text
lan-drop/
├── .gitattributes                # 锁定 scripts/*.sh 与 CI 配置为 LF 换行，确保 macOS CI 直接可执行
├── .gitignore
├── .github/
│   └── workflows/
│       └── release.yml           # GitHub Actions 双平台自动构建 (Win NSIS + macOS Apple Silicon/Intel DMG)
├── Cargo.toml                    # 最小化依赖 Feature 配置与 Release LTO 编译优化
├── Packager.toml                 # cargo-packager 声明式打包配置（仅启用 nsis 与 dmg）
├── build.rs                      # Windows 子系统资源与 .ico 彩色应用图标编译期内嵌
├── assets/
│   ├── icons/                    # 由 examples/gen_icons.rs 产出的标准多尺寸图标 (icon.ico, icon.icns, 32~512px png)
│   ├── macos/
│   │   └── Info.plist            # macOS 应用包配置 (LSUIElement=true, Retina, 局域网权限声明)
│   └── windows/
│       └── installer.nsi         # Windows NSIS 定制安装/卸载模板（授权 $INSTDIR\data 可写、卸载可选彻底清除配置与注册表）
├── examples/
│   └── gen_icons.rs              # 复用 src/icon.rs 导出 PNG/ICO/ICNS 打包图标资产（不进入发布版主程序体积）
├── scripts/
│   ├── package.ps1               # Windows 本地一键构建 Release 并打包中文 NSIS 安装包脚本
│   └── package.sh                # macOS 本地一键构建 Release、打包 .dmg 并完成 Ad-hoc 签名脚本
├── docs/
│   ├── PRODUCT.md                # 产品需求与架构设计文档
│   └── PLAN.md                   # 本实施计划与进度跟踪文档
├── prototype/                    # 已完成验证的前端交互原型
├── web/                          # 编译期内嵌至二进制的真实局域网网页端（纯浅色 M3）
│   ├── index.html
│   ├── styles.css
│   └── app.js
├── tests/
│   └── streaming_benchmark.rs    # 128 MB 真实 TCP 流式上传/下载内存恒定性与吞吐集成基准测试
└── src/
    ├── lib.rs                    # 库入口，对外暴露核心模块供主程序、集成测试与打包资产工具复用
    ├── main.rs                   # 入口：平台初始化（macOS Accessory 模式）、单实例检测、启动后台服务与 Iced Daemon
    ├── single_instance.rs        # 本地锁文件 + 127.0.0.1 环回唤醒信号，防止多开并支持二次双击唤起上传框
    ├── icon.rs                   # 纯代码超采样绘制彩色品牌 Logo（运行期托盘渲染与打包期图标资产导出复用）
    ├── config.rs                 # AppConfig 读写（Windows 优先 <安装目录>\data\config.toml，macOS 为 Application Support）、目录写权限校验、会话密钥轮换
    ├── network.rs                # 枚举活动物理网卡 IPv4，过滤 WSL/Docker/VPN/169.254.x.x 等虚拟网段
    ├── state.rs                  # 线程安全共享注册表、SSE 广播源、失效文件自动清理、临时 .part 文件清理
    ├── notify.rs                 # 跨平台原生通知与点击回调打开接收目录（绑定 com.landrop.app 应用标识）
    ├── tray.rs                   # 系统托盘生命周期、悬停提示刷新、托盘屏幕坐标提取与无阻塞左右键事件派发
    ├── server/
    │   ├── mod.rs                # ServerController：绑定 0.0.0.0:<Port>、启动冲突自动顺延、端口修改无缝热重启
    │   ├── assets.rs             # include_bytes! 内嵌网页资源零拷贝分发与 ETag 缓存头
    │   ├── auth.rs               # 密码常量时间比对、HttpOnly Cookie 会话鉴权中间件、单 IP 失败限流
    │   ├── download.rs           # 64KB 流式下载（委托 ServeFile 支持 HTTP Range 断点续传）与 RFC 5987 文件名头
    │   ├── upload.rs             # 流式 Multipart 接收、单文件硬限额、PartFileGuard 断流删残片、原子重命名防冲突
    │   └── sse.rs                # /api/events 实时推送共享列表变更与配置上限变更
    └── ui/
        ├── mod.rs                # Iced Daemon 多窗口状态机、系统浅色毛玻璃合成、跨提权拖拽支持与即用即毁管理
        ├── theme.rs              # Google Material Design 3 浅色毛玻璃 Token 与零软件阴影控件样式
        ├── tray_menu.rs          # 右键“浅色毛玻璃托盘菜单”（264px 动态高度、多网卡/正在共享子视图、失焦与 Esc 关闭）
        ├── upload_box.rs         # 左键“纯粹上传浮窗”（328×228 托盘锚定、不可拖动、置顶常驻、无底部计数栏、忽略 Esc/失焦）
        └── settings_win.rs       # 右键“统一配置小窗”（452×564 分组毛玻璃卡片、5 项配置编辑校验与保存）
```

---

## 2. 核心技术选型与 `Cargo.toml` 精确配置

为严格达成 **后台常驻 ~5~10 MB 极小内存** 与 **纯原生无 WebView / 无 GPU 驱动内存膨胀**，严格裁剪各依赖 Feature：

```toml
[package]
name = "lan-drop"
version = "0.1.0"
edition = "2024"
description = "极致轻量、常驻系统托盘的跨平台局域网文件传输桌面软件"
license = "MIT"

[dependencies]
# 桌面按需纯 CPU 2D 软件渲染 GUI（关闭 default-features，彻底排除 wgpu/DX12/Vulkan/Metal 驱动开销）
iced = { version = "0.14", default-features = false, features = ["tiny-skia", "tokio", "svg", "crisp"] }

# 原生系统托盘与系统级零开销毛玻璃合成（右键菜单改用按需自绘浅色毛玻璃浮窗）
tray-icon = { version = "0.29", default-features = false }
window-vibrancy = "0.9"

# 异步运行时与高性能嵌入式 Web 服务
tokio = { version = "1", features = ["rt-multi-thread", "net", "fs", "io-util", "sync", "time", "macros"] }
axum = { version = "0.8", default-features = false, features = ["http1", "json", "multipart", "tokio"] }
tower = { version = "0.5", features = ["util"] }
tower-http = { version = "0.6", features = ["fs"] }
futures-util = "0.3"

# 系统原生文件/目录对话框、剪贴板、打开目录与标准路径
rfd = { version = "0.18", default-features = false }
arboard = { version = "3.4", default-features = false }
open = "5.3"
dirs = "6.0"
network-interface = "2.0"

# 配置序列化与安全工具
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
toml = "0.8"
subtle = "2.6"
rand = "0.9"
percent-encoding = "2.3"

[target.'cfg(target_os = "windows")'.dependencies]
raw-window-handle = "0.6"
tauri-winrt-notification = "0.9"
windows-sys = { version = "0.59", features = [
    "Win32_Foundation",
    "Win32_Graphics_Dwm",
    "Win32_Graphics_Gdi",
    "Win32_Security",
    "Win32_System_Ole",
    "Win32_System_Threading",
    "Win32_UI_Controls",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
] }

[target.'cfg(target_os = "macos")'.dependencies]
objc2-foundation = { version = "0.3", default-features = false, features = ["std", "NSArray", "NSGeometry"] }
objc2-app-kit = { version = "0.3", default-features = false, features = ["std", "NSApplication", "NSScreen"] }

[profile.release]
opt-level = "s"
lto = "fat"
codegen-units = 1
strip = true
panic = "abort"
```

---

## 3. 关键架构机制与实现要点

### 3.1 线程模型与双端事件桥接

macOS 要求系统托盘（`NSStatusItem`）与窗口事件循环必须在**主线程**执行；内置 Web 服务器则在后台 Tokio 异步工作线程池中运行，两者通过无锁异步通道通信：

```mermaid
sequenceDiagram
    participant Main as 主线程 (Iced Daemon + Tray)
    participant State as AppSharedState (Arc/RwLock + Broadcast)
    participant Web as 后台 Tokio 任务 (Axum ServerController)
    participant Browser as 局域网访客浏览器

    Main->>Web: 启动 ServerController::spawn(port)
    Main->>Main: 左键点击托盘 -> 计算托盘 Rect 锚点 -> window::open(UploadBox)
    Main->>State: 拖入/选择文件 -> 注册原文件路径 (0 拷贝)
    State-->>Web: broadcast::Sender 推送 SseEvent::FilesUpdated
    Web-->>Browser: /api/events (SSE) 毫秒级刷新列表
    Main->>Main: 右键点击托盘 -> 若 UploadBox 打开立即 window::close -> 弹出毛玻璃托盘菜单
    Browser->>Web: POST /api/upload (流式分块上传)
    Web->>Web: BufWriter(256KB) 写 .part + 硬限额校验 + create_new 原子重命名
    Web-->>Main: 触发 notify::send_received_notification (点击打开保存目录)
```

### 3.2 关键技术细节保障

1. **左键上传浮窗精准托盘锚定、禁拖拽与交互约束**：
   - `TrayIconBuilder::new().with_menu_on_left_click(false).with_menu_on_right_click(false)` 彻底解耦左右键并避免阻塞式 Win32 `HMENU`；
   - 捕获 `TrayIconEvent::Click` 中的 `rect`（托盘图标物理屏幕坐标与尺寸）并结合当前显示器工作区（Work Area）与 DPI 缩放系数计算固定坐标 `Position::Specific(Point)`：
     - **Windows**：水平居中对齐托盘图标（超出屏幕右边缘时向内修正 `10px` 安全边距），垂直紧贴任务栏上沿向上偏移 `8px`；
     - **macOS**：水平对齐状态栏图标，垂直紧贴顶部菜单栏下沿向下偏移 `8px`；
   - `window::Settings` 设为 `size: Size::new(328.0, 228.0)`、`decorations: false`（彻底杜绝系统原生标题栏拖拽移动，自身 UI 亦不挂载任何 `drag_window` 手势）、`resizable: false`、`level: Level::AlwaysOnTop`、`exit_on_close_request: false`；
   - 窗口事件过滤：**不订阅也不响应 `keyboard::Key::Named(Named::Escape)` 与 `window::Event::Unfocused`**；仅在点击右上角 `×`、再次左键点托盘、或**收到托盘右键事件（`MouseButton::Right`）**时调用 `window::close(id)` 彻底销毁窗口实例并释放帧缓冲内存。

2. **球形金色魔晶石图标纯代码矢量切面绘制与零闪屏系统级毛玻璃合成（`src/icon.rs` & `window-vibrancy`）**：
   - **球形金色魔晶石图标**：采用 `4x` 超采样抗锯齿（MSAA）统一渲染任意分辨率（`16px` ~ `512px`）的多切面球形金色魔晶石 RGBA 图像（正圆球体测地线宝石三角切面结构 + 内发光白金能量核心 + 球面三维明暗曲率 + 晶棱高光线与星芒光点），运行期挂载至双平台系统托盘（无文字），打包期导出 `icon.ico`、`icon.icns` 与高清 PNG。
   - **桌面系统级零闪屏毛玻璃**：
     - **Windows**：禁用 `winit` 的旧版 `transparent: true`（规避空区域 `DwmEnableBlurBehindWindow` 屏蔽 Windows 11 系统背景材质），以 `visible: false` + `DWMWA_CLOAK = 1` 隐身三阶段初始化（早于 `ShowWindow` 挂载 `DwmExtendFrameIntoClientArea(-1)`、禁用弹窗淡入过渡、硬件圆角/冰蓝外描边与官方 `DWMSBT_TRANSIENTWINDOW` / `DWMSBT_MAINWINDOW`；Win10 自动运行时降级为直角细边与 Acrylic/Blur），剥离 `WS_SYSMENU` 残影并在隐身态完成弹窗前景聚焦与 `tiny-skia` 首帧绘制后原子解除隐身；上传浮窗与设置窗通过 `WM_NCACTIVATE` 子类拦截在失焦后保持毛玻璃在线。
     - **macOS**：保持 `transparent: true`，通过 `window-vibrancy` 挂载 `NSVisualEffectMaterial::HudWindow` + `NSVisualEffectState::Active` 浅色原生毛玻璃并先挂好材质再一次性显现。

3. **极致低内存保障：定向映射系统 UI 字体**：
   - 禁用全盘扫描系统字体目录（规避 `fontdb::load_system_fonts()` 索引数百个字体带来的 15MB+ 常驻内存）；
   - 启动 UI 时仅按需读取/映射平台标准内置字体路径（Windows: `C:\Windows\Fonts\msyh.ttc` 与 `segoeui.ttf`；macOS: `/System/Library/Fonts/PingFang.ttc`），既保证中文清晰渲染且二进制 0 KB 字体体积膨胀，又将空闲内存稳控在 **5~10 MB**。

4. **大文件流式传输与 `PartFileGuard` 安全落盘（`src/server/upload.rs` & `download.rs`）**：
   - **下载**：校验共享 ID 对应磁盘文件存在后，调用 `tower_http::services::ServeFile::new(&path).oneshot(req)`（内部 `64 KB` 定长流式读取，原生支持 `Range` / `206 Partial Content`），并注入 `Content-Disposition: attachment; filename="..."; filename*=UTF-8''...`。若原文件已被外部删除，立即从内存注册表移除并广播 SSE 更新。
   - **上传**：路由挂载 `DefaultBodyLimit::disable()`，通过 `field.chunk().await` 逐块读取并写入 `BufWriter::with_capacity(256 * 1024, temp_file)`（临时文件名为 `.landrop-{uuid}.part`）：
     - 自定义 RAII 守卫 `PartFileGuard`：若协程因客户端断网、取消上传或超出单文件大小上限提前退出而未调用 `.commit()`，`Drop` 实现自动物理删除 `.part` 残片；
     - 清洗非法路径字符与 Windows 保留设备名后，循环尝试 `name.ext`、`name (1).ext`、`name (2).ext` 配合原子文件创建锁完成最终重命名落盘，杜绝并发竞态与覆盖已有文件。

5. **Web 服务无缝热重启（`src/server/mod.rs`）**：
   - 使用 `tokio::net::TcpListener::bind(("0.0.0.0", new_port)).await` **先预绑定验证新端口可用**（若已被占用则直接向设置窗口返回友好错误，原端口服务继续无损运行）；
   - 新端口绑定成功后，通过 `oneshot::Sender` 触发旧 `axum::serve` 实例的 `with_graceful_shutdown`，同时立即在新 `TcpListener` 上启动新服务实例并刷新右键菜单访问地址。

### 3.3 跨平台打包与安装架构（Windows NSIS & macOS DMG）

1. **统一打包配置（`Packager.toml`）**：
   - 使用 `cargo-packager` 管理双平台安装包构建，产物统一输出至 `dist/` 目录（不产出 Windows 绿色免安装版）：
     - **应用唯一标识**：`identifier = "com.landrop.app"`。在 Windows NSIS 安装时自动绑定至开始菜单快捷方式的 `AppUserModelID`，使 `tauri-winrt-notification` 发送的系统通知自带正式版 `LanDrop` 标题与彩色图标；在 macOS 映射为 `CFBundleIdentifier`。
     - **Windows NSIS 配置**：`formats = ["nsis"]`，内置 `languages = ["SimpChinese", "English"]`，`installer-mode = "perMachine"`（固定为所有用户安装、跳过“选择用户”向导页，默认目录 `C:\Program Files\LanDrop` 且支持自定义选择任意安装目录），创建开始菜单及可选桌面快捷方式，升级与卸载前自动停止后台运行中的 `lan-drop.exe` 进程，并在 Windows“设置 -> 应用”注册标准卸载程序。
     - **macOS DMG 配置**：`formats = ["dmg"]`，注入 `assets/macos/Info.plist`（声明 `LSUIElement = true` 从系统启动第 0 帧隐藏 Dock 栏图标，声明 `NSHighResolutionCapable = true` 与 `NSLocalNetworkUsageDescription` 局域网传输权限说明），配置 `.dmg` 拖拽窗口布局（左侧 `LanDrop.app`，右侧 `Applications` 快捷入口），并在打包脚本与 CI 中执行 `codesign --force --deep --sign -` Ad-hoc 签名以兼容 Apple Silicon 安全策略。

2. **本地一键打包脚本与 GitHub Actions 自动发布流水线**：
   - `scripts/package.ps1`（Windows）：一键执行 Release 编译并调用 `cargo packager --release --formats nsis` 产出 `LanDrop_<version>_x64-setup.exe`。
   - `scripts/package.sh`（macOS）：一键执行 Release 编译、调用 `cargo packager --release --formats dmg` 并完成签名校验，产出 `LanDrop_<version>_<arch>.dmg`。
   - `.github/workflows/release.yml`：监听 `v*` 版本标签推送及手动 `workflow_dispatch`，矩阵并发运行：
     - `windows-latest` → 编译 `x86_64-pc-windows-msvc` 并打包 Windows NSIS `setup.exe`；
     - `macos-latest` → 分别编译 `aarch64-apple-darwin`（M 系列芯片）与 `x86_64-apple-darwin`（Intel 芯片）并打包两款 `.dmg` 镜像；
     - 自动生成 `SHA256SUMS.txt` 并挂载全套安装包至 GitHub Release 页面。

---

## 4. 验证与交付测试计划

### 4.1 自动化单元与集成测试（`cargo test`）
- **`config` & `network` 单元测试**：TOML 序列化/反序列化默认值兼容、无效端口与不可写目录拦截、虚拟网卡过滤准确性、密码修改后 `session_epoch` 轮换验证。
- **`upload` 文件名清洗与防冲突测试**：路径穿越攻击串（`../../evil.exe`、Windows 保留字 `CON.txt`、非法符号）清洗验证；并发同名文件自动递增 `file (1).ext`、`file (2).ext` 验证。
- **`server` 全接口 `oneshot` 集成测试**：
  1. 免密模式与开启密码保护模式下的访问拦截、`POST /api/auth` Cookie 颁发、改密后旧 Cookie 立即 `401` 失效、连续输错密码限流拦截；
  2. 添加/删除共享文件时的 `/api/files` 列表一致性与外部删文件后的 `404` 自动剔除；
  3. `/api/files/{id}/download` 完整流式下载与 `Range: bytes=100-199` (`206 Partial Content`) 断点续传校验；
  4. `/api/upload` 多文件流式上传落盘校验、超过 `max_upload_bytes` 时的 `413` 实时断流与 `.part` 零残留校验、中途断流后的 `.part` 自动清理校验。

### 4.2 安装包构建、性能与手工验收清单
- **代码质量检查**：`cargo fmt --check` 与 `cargo clippy --all-targets -- -D warnings` 零警告通过。
- **打包与安装卸载闭环验证**：
  - 在本机运行 `scripts/package.ps1` 成功构建出 `LanDrop_0.1.0_x64-setup.exe` NSIS 安装包；
  - 执行中文 NSIS 安装向导，验证自定义目录安装、开始菜单/桌面彩色图标生成、启动运行、原生通知点击跳转及标准卸载清理流程；
  - 静态校验 `Packager.toml`、`assets/macos/Info.plist` 与 `.github/workflows/release.yml` 语法及字段完整性。
- **内存与性能实测**：
  - 启动静默驻留托盘后，检查进程工作集内存（目标空闲 **~5~10 MB**，CPU `0%`）；
  - 反复打开/关闭“纯粹上传浮窗”与“统一配置小窗” 10 次，验证窗口关闭后内存立即回落、无内存泄漏；
  - 传输 `> 1 GB` 大文件（上传与下载），确认进程内存平稳恒定、无随文件大小增长的内存峰值。
- **核心交互逐项核验**：
  - 托盘仅显示金色魔晶石立体图标（无文字），桌面弹窗与网页端均呈现通透浅色毛玻璃质感；
  - 左键打开上传浮窗后：不可拖动、点击桌面其他窗口不消失、按 `Esc` 不关闭、拖入文件夹友好报错、拖入多文件常驻且网页端实时出现、右键点击托盘时上传浮窗自动关闭并弹出右键菜单；
  - 右键菜单复制 `IP:Port`、`正在共享 (N) ▸` 子菜单单个取消与一键清空、设置小窗 5 项修改（含改端口无缝热重启、改密码网页即时锁屏）、接收文件弹出系统通知且点击直达接收目录、退出后重启共享列表已清空。
