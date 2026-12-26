//! SSE (`/api/events`) 实时事件推送：同步主机共享列表变化、上传上限变更与鉴权失效通知。

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::response::IntoResponse;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio::sync::broadcast::error::RecvError;

use crate::server::ServerContext;
use crate::state::SseEvent;

/// `GET /api/events`：建立轻量长连接，主机增删共享文件或调整配置时毫秒级推送。
pub async fn sse_events(State(ctx): State<Arc<ServerContext>>) -> impl IntoResponse {
    let rx = ctx.app.subscribe_events();
    let shutdown_rx = ctx.shutdown_rx.clone();
    let app = Arc::clone(&ctx.app);

    let stream = futures_util::stream::unfold(
        (rx, shutdown_rx, app, false),
        |(mut rx, mut shutdown_rx, app, sent_ready)| async move {
            if !sent_ready {
                let evt = Event::default().event("ready").data("ok");
                return Some((Ok::<Event, Infallible>(evt), (rx, shutdown_rx, app, true)));
            }

            loop {
                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            return None;
                        }
                    }
                    msg = rx.recv() => {
                        match msg {
                            Ok(SseEvent::FilesUpdated) => {
                                let evt = Event::default().event("files").data("updated");
                                return Some((Ok(evt), (rx, shutdown_rx, app, true)));
                            }
                            Ok(SseEvent::ConfigUpdated) => {
                                let cfg = app.config();
                                let data = serde_json::json!({
                                    "max_upload_bytes": cfg.max_upload_bytes,
                                }).to_string();
                                let evt = Event::default().event("config").data(data);
                                return Some((Ok(evt), (rx, shutdown_rx, app, true)));
                            }
                            Ok(SseEvent::AuthChanged) => {
                                let evt = Event::default().event("auth_changed").data("rotated");
                                return Some((Ok(evt), (rx, shutdown_rx, app, true)));
                            }
                            Err(RecvError::Lagged(_)) => {
                                // 慢客户端滞后时合并为一次全量刷新信号
                                let evt = Event::default().event("files").data("resync");
                                return Some((Ok(evt), (rx, shutdown_rx, app, true)));
                            }
                            Err(RecvError::Closed) => return None,
                        }
                    }
                }
            }
        },
    );

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}
