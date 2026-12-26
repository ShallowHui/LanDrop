//! 内置异步 Web 服务组装与生命周期控制器（含 `TCP_NODELAY`、启动端口顺延及改端口热重启）。

pub mod assets;
pub mod auth;
pub mod download;
pub mod sse;
pub mod upload;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::connect_info::Connected;
use axum::middleware;
use axum::routing::{get, post};
use axum::serve::IncomingStream;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, oneshot, watch};
use tokio::task::JoinHandle;

use crate::server::auth::AuthRateLimiter;
use crate::state::AppState;

/// Web 路由共享上下文。
pub struct ServerContext {
    pub app: Arc<AppState>,
    pub rate_limiter: AuthRateLimiter,
    pub commit_lock: Mutex<()>,
    pub shutdown_rx: watch::Receiver<bool>,
}

/// 构建完整 Axum 路由（供真实服务与 `oneshot` 集成测试共用）。
pub fn build_router(ctx: Arc<ServerContext>) -> Router {
    let protected = Router::new()
        .route("/api/files", get(download::list_files))
        .route("/api/events", get(sse::sse_events))
        .route("/api/files/{id}/download", get(download::download_file))
        .route(
            "/api/upload",
            post(upload::upload_files).layer(DefaultBodyLimit::disable()),
        )
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&ctx),
            auth::require_auth,
        ));

    Router::new()
        .route("/", get(assets::serve_index))
        .route("/styles.css", get(assets::serve_css))
        .route("/app.js", get(assets::serve_js))
        .route("/favicon.svg", get(assets::serve_favicon))
        .route("/api/status", get(auth::get_status))
        .route("/api/auth", post(auth::post_auth))
        .route("/api/logout", post(auth::post_logout))
        .merge(protected)
        .with_state(ctx)
}

/// 客户端对端地址包装（适配自定义 `NoDelayListener` 的 `Connected` 提取）。
#[derive(Debug, Clone, Copy)]
pub struct ClientPeer(pub SocketAddr);

/// 自定义 Listener 包装：对每个接入 TCP 连接开启 `TCP_NODELAY`，降低小包与控制帧延迟。
struct NoDelayListener {
    inner: TcpListener,
}

impl Connected<IncomingStream<'_, NoDelayListener>> for ClientPeer {
    fn connect_info(stream: IncomingStream<'_, NoDelayListener>) -> Self {
        Self(*stream.remote_addr())
    }
}

impl axum::serve::Listener for NoDelayListener {
    type Io = TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.inner.accept().await {
                Ok((stream, addr)) => {
                    let _ = stream.set_nodelay(true);
                    return (stream, addr);
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> tokio::io::Result<Self::Addr> {
        self.inner.local_addr()
    }
}

/// 启动结果：包含控制器句柄、实际绑定端口以及是否因端口冲突触发了自动顺延。
pub struct ServerStartOutcome {
    pub controller: ServerController,
    pub actual_port: u16,
    pub port_fallback: bool,
}

struct RunningInstance {
    graceful_tx: oneshot::Sender<()>,
    sse_shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<()>,
}

/// 后台 Web 服务控制器，支持端口冲突自动顺延、改端口无缝热重启与优雅停机。
pub struct ServerController {
    app: Arc<AppState>,
    running: Option<RunningInstance>,
}

impl ServerController {
    /// 启动后台 Web 服务，绑定 `0.0.0.0:<preferred_port>`；若端口被占用则自动回退绑定系统分配可用端口。
    pub async fn start(
        app: Arc<AppState>,
        preferred_port: u16,
    ) -> std::io::Result<ServerStartOutcome> {
        let (listener, port_fallback) = match TcpListener::bind(("0.0.0.0", preferred_port)).await {
            Ok(l) => (l, false),
            Err(_) => {
                let fallback = TcpListener::bind(("0.0.0.0", 0)).await?;
                (fallback, true)
            }
        };

        let actual_port = listener.local_addr()?.port();
        app.set_active_port(actual_port);
        let running = spawn_instance(Arc::clone(&app), listener);

        Ok(ServerStartOutcome {
            controller: Self {
                app,
                running: Some(running),
            },
            actual_port,
            port_fallback,
        })
    }

    /// 切换监听至新端口：先预绑定验证新端口可用，失败时原服务继续无损运行。
    pub async fn restart_on_port(&mut self, new_port: u16) -> Result<(), String> {
        if new_port == self.app.active_port() {
            return Ok(());
        }

        let listener = TcpListener::bind(("0.0.0.0", new_port))
            .await
            .map_err(|err| format!("端口 {new_port} 已被其他进程占用或无法绑定：{err}"))?;

        let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(new_port);

        self.stop_current().await;
        self.app.set_active_port(actual_port);
        self.running = Some(spawn_instance(Arc::clone(&self.app), listener));
        Ok(())
    }

    /// 优雅关闭当前运行中的 Web 服务并释放监听端口。
    pub async fn shutdown(&mut self) {
        self.stop_current().await;
    }

    async fn stop_current(&mut self) {
        if let Some(inst) = self.running.take() {
            // 先通知所有打开中的 SSE 长连接退出，避免阻塞 graceful shutdown
            let _ = inst.sse_shutdown_tx.send(true);
            let _ = inst.graceful_tx.send(());
            let _ = tokio::time::timeout(Duration::from_secs(2), inst.task).await;
        }
    }
}

fn spawn_instance(app: Arc<AppState>, listener: TcpListener) -> RunningInstance {
    let (sse_shutdown_tx, shutdown_rx) = watch::channel(false);
    let (graceful_tx, graceful_rx) = oneshot::channel::<()>();

    let ctx = Arc::new(ServerContext {
        app,
        rate_limiter: AuthRateLimiter::new(),
        commit_lock: Mutex::new(()),
        shutdown_rx,
    });
    let router = build_router(ctx);
    let wrapped = NoDelayListener { inner: listener };

    let task = tokio::spawn(async move {
        let server = axum::serve(
            wrapped,
            router.into_make_service_with_connect_info::<ClientPeer>(),
        )
        .with_graceful_shutdown(async move {
            let _ = graceful_rx.await;
        });
        let _ = server.await;
    });

    RunningInstance {
        graceful_tx,
        sse_shutdown_tx,
        task,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode, header};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;
    use crate::config::AppConfig;
    use crate::state::generate_random_hex;

    fn test_temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("landrop-srv-{tag}-{}", generate_random_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_test_router(cfg: AppConfig) -> (Arc<AppState>, Router, watch::Sender<bool>) {
        let app = Arc::new(AppState::new(cfg));
        let (tx, rx) = watch::channel(false);
        let ctx = Arc::new(ServerContext {
            app: Arc::clone(&app),
            rate_limiter: AuthRateLimiter::new(),
            commit_lock: Mutex::new(()),
            shutdown_rx: rx,
        });
        let router = build_router(ctx);
        (app, router, tx)
    }

    fn build_multipart_body(boundary: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (name, bytes) in files {
            body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            body.extend_from_slice(
                format!(
                    "Content-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
                     Content-Type: application/octet-stream\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        body
    }

    #[tokio::test]
    async fn static_assets_support_etag_and_304() {
        let dir = test_temp_dir("etag");
        let (_, router, _tx) = make_test_router(AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        });

        let resp = router
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let etag = resp
            .headers()
            .get(header::ETAG)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();

        let resp_304 = router
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header(header::IF_NONE_MATCH, etag)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_304.status(), StatusCode::NOT_MODIFIED);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn auth_cookie_rotation_logout_and_rate_limiting() {
        let dir = test_temp_dir("auth");
        let cfg = AppConfig {
            save_dir: dir.clone(),
            auth_enabled: true,
            password: "pin-9527".into(),
            ..AppConfig::default()
        };
        let (app, router, _tx) = make_test_router(cfg.clone());

        // 未登录访问受保护接口应返回 401
        let unauthed = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/files")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthed.status(), StatusCode::UNAUTHORIZED);

        // 登录成功下发 HttpOnly Cookie
        let login = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/auth")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"password":"pin-9527"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login.status(), StatusCode::OK);
        let set_cookie = login
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Strict"));
        let cookie_pair = set_cookie.split(';').next().unwrap().to_owned();

        // 持有效 Cookie 访问 /api/files 成功
        let authed = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/files")
                    .header(header::COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authed.status(), StatusCode::OK);

        // 修改密码后会话令牌自动轮换，旧 Cookie 立刻失效返回 401
        let mut updated_cfg = cfg;
        updated_cfg.password = "new-pass-888".into();
        app.apply_config(updated_cfg);

        let invalidated = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/files")
                    .header(header::COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalidated.status(), StatusCode::UNAUTHORIZED);

        // 连续输错 5 次密码触发 429 防爆破限流
        for attempt in 1..=5 {
            let bad = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/auth")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(r#"{"password":"wrong"}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
            if attempt < 5 {
                assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
            } else {
                assert_eq!(bad.status(), StatusCode::TOO_MANY_REQUESTS);
                assert!(bad.headers().contains_key(header::RETRY_AFTER));
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_supports_full_range_and_prunes_missing_source() {
        let dir = test_temp_dir("download");
        let source = dir.join("测试报告.txt");
        let payload: Vec<u8> = (0..1024u32).map(|i| (i % 251) as u8).collect();
        fs::write(&source, &payload).unwrap();

        let (app, router, _tx) = make_test_router(AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        });
        let add_res = app.add_shared_paths(std::slice::from_ref(&source));
        assert_eq!(add_res.added, 1);
        let file_id = app.list_shared_files_pruned()[0].id.clone();

        // 完整下载 + UTF-8 Content-Disposition 检查
        let full = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files/{file_id}/download"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(full.status(), StatusCode::OK);
        let disp = full
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        assert!(disp.contains("filename*=UTF-8''"));
        let full_bytes = full.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(full_bytes.as_ref(), payload.as_slice());

        // Range 断点续传请求 -> 206 Partial Content
        let partial = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files/{file_id}/download"))
                    .header(header::RANGE, "bytes=100-199")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        let partial_bytes = partial.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(partial_bytes.as_ref(), &payload[100..200]);

        // 外部删除源文件后请求下载 -> 404 且自动剔除注册表
        fs::remove_file(&source).unwrap();
        let gone = router
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files/{file_id}/download"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
        assert!(app.list_shared_files_pruned().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn upload_handles_collision_renaming_limit_rejection_and_zero_part_leak() {
        let dir = test_temp_dir("upload");
        let (app, router, _tx) = make_test_router(AppConfig {
            save_dir: dir.clone(),
            max_upload_bytes: Some(1024),
            ..AppConfig::default()
        });
        let (rx_tx, mut rx_rx) = tokio::sync::mpsc::unbounded_channel();
        app.set_received_notifier(rx_tx);

        // 预先存在同名文件，验证绝不覆盖并自动递增 report (1).txt、report (2).txt
        fs::write(dir.join("report.txt"), b"existing-host-file").unwrap();

        let boundary = "----LanDropBoundaryTest123";
        let body = build_multipart_body(
            boundary,
            &[
                ("../../report.txt", b"first-upload"),
                ("report.txt", b"second-upload"),
            ],
        );

        let resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/upload")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 原文件完好无损，新文件依次递增落盘
        assert_eq!(
            fs::read(dir.join("report.txt")).unwrap(),
            b"existing-host-file"
        );
        assert_eq!(
            fs::read(dir.join("report (1).txt")).unwrap(),
            b"first-upload"
        );
        assert_eq!(
            fs::read(dir.join("report (2).txt")).unwrap(),
            b"second-upload"
        );

        // 收发隔离验证：访客上传的文件绝不能进入主机共享列表
        assert!(app.list_shared_files_pruned().is_empty());

        // 通知通道收到 2 条落盘事件
        let ev1 = rx_rx.try_recv().unwrap();
        let ev2 = rx_rx.try_recv().unwrap();
        assert_eq!(ev1.saved_name, "report (1).txt");
        assert_eq!(ev2.saved_name, "report (2).txt");

        // 超出单文件硬限额（2048 > 1024）-> 413 且目录内零 .part 残片
        let oversize = vec![0xABu8; 2048];
        let body_big = build_multipart_body(boundary, &[("too_big.bin", &oversize)]);
        let resp_big = router
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/upload")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(body_big))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_big.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(!dir.join("too_big.bin").exists());

        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty(), "超限中断后不应残留任何 .part 文件");

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn upload_midstream_abort_leaves_zero_part_files() {
        let dir = test_temp_dir("upload-abort");
        let (_, router, _tx) = make_test_router(AppConfig {
            save_dir: dir.clone(),
            max_upload_bytes: Some(10 * 1024 * 1024),
            ..AppConfig::default()
        });

        let boundary = "----LanDropAbortBoundary999";
        let (chunk_tx, mut chunk_rx) =
            tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(4);

        let stream = futures_util::stream::poll_fn(move |cx| chunk_rx.poll_recv(cx));
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/upload")
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from_stream(stream))
            .unwrap();

        // 发送 multipart 头和首块数据，使服务端在接收目录实际创建并写入 .part 文件
        let first_chunk = format!(
            "--{boundary}\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"aborted.bin\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        );
        chunk_tx
            .send(Ok(axum::body::Bytes::from(first_chunk)))
            .await
            .unwrap();
        chunk_tx
            .send(Ok(axum::body::Bytes::from(vec![0xCDu8; 64 * 1024])))
            .await
            .unwrap();

        // 在传输中途取消（abort）上传任务，模拟浏览器点击「取消」或客户端断网
        let handle = tokio::spawn(async move {
            let _ = router.oneshot(req).await;
        });

        // 等待 .part 文件真正被创建出来
        let mut saw_part = false;
        for _ in 0..40 {
            let has_part = fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".part"));
            if has_part {
                saw_part = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(saw_part, "测试前提失败：上传中途应已创建 .part 临时文件");

        handle.abort();
        let _ = handle.await;
        drop(chunk_tx);

        // 等待 PartFileGuard 清理（含 Windows 异步句柄释放后的短延迟重试）
        let mut cleaned = false;
        for _ in 0..30 {
            let has_part = fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".part"));
            if !has_part {
                cleaned = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(cleaned, "上传协程中途被取消后不应残留任何 .part 临时文件");
        assert!(!dir.join("aborted.bin").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn server_controller_hot_restarts_and_falls_back_on_port_conflict() {
        let dir = test_temp_dir("hot-restart");
        let app = Arc::new(AppState::new(AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        }));

        // 故意先占用一个端口，测试启动冲突自动顺延
        let occupied = TcpListener::bind(("0.0.0.0", 0)).await.unwrap();
        let busy_port = occupied.local_addr().unwrap().port();

        let outcome = ServerController::start(Arc::clone(&app), busy_port)
            .await
            .unwrap();
        assert!(outcome.port_fallback);
        assert_ne!(outcome.actual_port, busy_port);
        assert_eq!(app.active_port(), outcome.actual_port);

        let mut controller = outcome.controller;

        // 尝试热重启至被占用的端口应报错且保持原端口不中断
        let prev_port = app.active_port();
        assert!(controller.restart_on_port(busy_port).await.is_err());
        assert_eq!(app.active_port(), prev_port);

        // 释放占用端口后热重启成功
        drop(occupied);
        controller.restart_on_port(busy_port).await.unwrap();
        assert_eq!(app.active_port(), busy_port);

        // 实测新端口可正常连通
        let stream = TcpStream::connect(("127.0.0.1", busy_port)).await;
        assert!(stream.is_ok());

        controller.shutdown().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn sse_streams_ready_files_updates_and_closes_on_shutdown() {
        let dir = test_temp_dir("sse");
        let sample = dir.join("hello.txt");
        fs::write(&sample, b"hello").unwrap();

        let (app, router, shutdown_tx) = make_test_router(AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        });

        let resp = router
            .oneshot(
                Request::builder()
                    .uri("/api/events")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 触发共享文件添加并随后关闭流，验证事件序列完整送达且流干净结束
        let mut body = resp.into_body();
        let first_frame = body.frame().await.unwrap().unwrap();
        let first_text = String::from_utf8_lossy(first_frame.data_ref().unwrap()).into_owned();
        assert!(first_text.contains("event: ready"));

        app.add_shared_paths(std::slice::from_ref(&sample));
        let second_frame = body.frame().await.unwrap().unwrap();
        let second_text = String::from_utf8_lossy(second_frame.data_ref().unwrap()).into_owned();
        assert!(second_text.contains("event: files"));

        let _ = shutdown_tx.send(true);
        assert!(body.frame().await.is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
