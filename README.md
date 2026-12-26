# LanDrop

<p align="center">
  <img src="./assets/icons/icon-128.png" alt="LanDrop Logo" width="96" height="96" />
</p>

<p align="center">
  <strong>极致轻量、常驻系统托盘的跨平台局域网文件传输桌面软件</strong>
</p>

<p align="center">
  纯 Rust 原生实现 · 零 WebView / Electron · 静默私有内存 ~3 MB · 浅色毛玻璃 Material Design 3 视觉
</p>

<div align="center">

[![Release Build & Package](https://github.com/ShallowHui/LanDrop/actions/workflows/release.yml/badge.svg)](https://github.com/ShallowHui/LanDrop/actions/workflows/release.yml)

</div>

---

## 核心特性

- **极致轻量与低内存**：纯 Rust 原生构建，桌面小窗基于 `iced`（纯 CPU 2D 软件渲染器 `tiny-skia`，彻底剥离 `wgpu` 与浏览器内核）配合系统级毛玻璃合成（`window-vibrancy`），启动零窗口分配、窗口关闭即彻底销毁释放内存；Windows 实测单可执行文件仅 **~5 MB**，静默驻留私有内存约 **3 MB**、空闲 CPU **0.0%**。
- **高速流式传输，大文件零内存膨胀**：内置 `tokio` + `axum` 异步 Web 服务，下载采用 `64 KB` 定长流式传输（原生支持 HTTP `Range` 断点续传与多线程分段下载），上传采用 `256 KB` 缓冲流式落盘，实测单机回环流式上传 **420+ MB/s**、下载 **930+ MB/s**，内存占用恒定不随文件体积增长。
- **收发隐私隔离**：网页端仅展示主机通过托盘主动添加的共享文件；局域网访客上传的文件直接落盘至主机接收目录，**绝不公开展示给其他访客**。共享列表仅驻留内存，软件退出自动清空。
- **即开即用，通透毛玻璃视觉**：
  - **托盘图标**：纯彩色“球形金色魔晶石”图形图标（无文字角标），Windows 驻留系统托盘不占任务栏，macOS 以 `Accessory`（`LSUIElement`）模式驻留菜单栏不占 Dock 栏。
  - **左键纯粹上传浮窗**：固定锚定在托盘图标旁、置顶常驻、不可拖动、不因失焦或 `Esc` 误关；界面极简纯粹（不常驻显示总共享计数），支持单/多文件拖拽或点击选择（自动去重、友好拦截文件夹、兼容提权环境拖拽），添加后实时通过 SSE 毫秒级推送给局域网内所有已打开网页的设备。
  - **右键浅色毛玻璃托盘菜单**：按需创建、失焦或按 `Esc` 即销毁释放内存；自动识别物理局域网 IPv4（智能过滤回环、`169.254.x.x`、WSL/Docker/VMware/Tailscale/Clash 等虚拟网卡）一键复制访问地址、本机浏览器预览、打开接收目录、“正在共享 (N) ▸”子视图单个取消或一键清空、打开偏好设置与优雅退出；右键点击托盘时若上传浮窗已打开会同一帧即刻关闭。
  - **统一配置小窗（5 项核心设置）**：默认保存位置、单文件上传大小上限（默认 `2 GB`，可选不限制）、服务端口（默认 `8080`，修改后无缝热重启且启动冲突自动顺延）、接收完成系统通知（Windows 点击通知直达接收目录）、可选访问密码 / PIN 码保护（`HttpOnly` + `SameSite=Strict` 会话 Cookie、修改密码旧会话立即失效、单 IP 防爆破限流）。
  - **零框架内嵌网页端**：固定清爽浅色毛玻璃 Material Design 3 响应式界面（适配手机、平板与电脑浏览器），编译期静态内嵌至单一二进制文件，支持多文件 XHR 队列上传（实时进度、速率、随时取消、超限与文件夹拦截）。

## 安全与隐私承诺

- **零外网连接与零遥测**：不请求任何外部域名、CDN 或统计服务，不篡改系统网卡、DNS、代理、路由或防火墙配置。
- **数据落盘克制透明**：
  - Windows 上配置与运行锁文件统一保存在 `<安装目录>\data\`（仅安装目录只读时回退 `%APPDATA%\lan-drop\`），卸载向导支持勾选 **“同时删除配置文件与全部程序数据（彻底卸载干净）”** 实现零文件、零空目录、零注册表残留；
  - macOS 遵循系统代码签名规范，配置保存在 `~/Library/Application Support/lan-drop/`。
- **安全落盘与防覆盖**：严格清洗上传文件名中的路径穿越字符与非法保留设备名；同名文件自动按 `file (1).ext` 递增重命名绝不覆盖原文件；上传中断或超限通过 RAII 守卫立刻物理删除 `.landrop-*.part` 残片。

## 安装与使用

### Windows（NSIS 标准安装包）
1. 从 [Releases](https://github.com/ShallowHui/LanDrop/releases) 下载 `LanDrop_<version>_x64-setup.exe` 并运行中文安装向导。
2. 启动后点击右下角系统托盘中的**金色魔晶石图标**：
   - **左键单击**：弹出/关闭置顶共享上传框，拖入或选择文件即可共享；
   - **右键单击**：复制局域网访问地址 `http://<IP>:<端口>`、管理正在共享的文件或打开偏好设置。
3. 同一局域网内的手机、平板或电脑浏览器打开该地址即可下载主机共享文件或向主机发送文件。

### macOS（DMG 镜像包）
1. 从 [Releases](https://github.com/ShallowHui/LanDrop/releases) 下载对应架构（Apple Silicon `aarch64` / Intel `x64`）的 `.dmg` 文件。
2. 打开镜像将 `LanDrop.app` 拖入 `Applications` 文件夹启动，在顶部菜单栏点击金色魔晶石图标使用。

## 本地开发、测试与打包

### 环境要求
- Rust `1.88+`（Edition 2024）
- 本地打包需安装 `cargo-packager`：
  ```bash
  cargo install cargo-packager --locked
  ```

### 常用命令
```bash
# 运行全部单元、集成及 128 MB 真实 TCP 流式基准测试
cargo test

# 代码格式与 Clippy 零警告检查
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# 重新生成多规格球形金色魔晶石图标资产（PNG / ICO / ICNS）
cargo run --example gen_icons

# 本地运行开发版
cargo run
```

### 一键打包安装包
- **Windows（产出 `dist/LanDrop_<version>_x64-setup.exe`）**：
  ```powershell
  .\scripts\package.ps1
  ```
- **macOS（产出 `dist/*.dmg`，含 Ad-hoc 签名）**：
  ```bash
  chmod +x ./scripts/package.sh
  ./scripts/package.sh
  ```
- **云端双平台自动发布**：推送 `v*` 版本标签（如 `git tag v0.1.0 && git push origin v0.1.0`）将自动触发 `.github/workflows/release.yml`，并行构建 Windows NSIS 安装包、macOS `aarch64`/`x64` DMG 及 `SHA256SUMS.txt` 并发布至 GitHub Releases。

## 项目结构

```text
lan-drop/
├── assets/
│   ├── icons/                # 多规格球形金色魔晶石图标（PNG / ICO / ICNS）
│   ├── macos/Info.plist      # macOS 应用包配置（LSUIElement、Retina、局域网权限说明）
│   └── windows/installer.nsi # Windows NSIS 定制安装/彻底卸载模板
├── docs/
│   ├── PRODUCT.md            # 产品需求与架构设计文档
│   └── PLAN.md               # 实施计划与开发进度跟踪
├── examples/gen_icons.rs     # 复用 src/icon.rs 导出多规格打包图标资产
├── scripts/                  # Windows (package.ps1) & macOS (package.sh) 一键打包脚本
├── src/                      # Rust 核心源码（配置/网卡/状态机/异步 Web 服务/托盘/毛玻璃 UI）
├── tests/                    # 大文件真实 TCP 流式传输基准测试
├── web/                      # 编译期内嵌的零框架浅色毛玻璃 Material Design 3 网页端
├── Cargo.toml
└── Packager.toml
```

## 相关文档

- [产品需求与架构设计文档](./docs/PRODUCT.md)
- [实施计划与进度跟踪](./docs/PLAN.md)

## License

MIT
