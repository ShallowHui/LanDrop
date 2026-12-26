//! 64KB 定长缓冲区流式下载接口与 RFC 5987 UTF-8 文件名头。
//!
//! 委托 `tower_http::services::ServeFile` 执行底层 `tokio::fs::File` 流式传输，
//! 原生支持 HTTP `Range` / `206 Partial Content` 断点续传与并发分段高速下载。

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::server::ServerContext;
use crate::state::PublicSharedFile;

/// RFC 5987 attr-char 白名单之外全部执行 UTF-8 百分号编码。
const RFC5987_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'#')
    .remove(b'$')
    .remove(b'&')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'^')
    .remove(b'_')
    .remove(b'`')
    .remove(b'|')
    .remove(b'~');

const STREAM_CHUNK_SIZE: usize = 64 * 1024;

#[derive(Debug, Serialize)]
struct FilesListResponse {
    files: Vec<PublicSharedFile>,
}

/// `GET /api/files`：返回主机当前有效对外共享文件列表（自动剔除已失效源文件）。
pub async fn list_files(State(ctx): State<Arc<ServerContext>>) -> Response {
    let files: Vec<PublicSharedFile> = ctx
        .app
        .list_shared_files_pruned()
        .iter()
        .map(PublicSharedFile::from)
        .collect();
    Json(FilesListResponse { files }).into_response()
}

/// `GET /api/files/{id}/download`：按 ID 流式下载共享文件，支持 `Range` 断点续传。
pub async fn download_file(
    State(ctx): State<Arc<ServerContext>>,
    Path(id): Path<String>,
    request: Request,
) -> Response {
    let Some(shared) = ctx.app.get_shared_file_checked(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "该共享文件已取消共享或源文件已被移动/删除"
            })),
        )
            .into_response();
    };

    let service = ServeFile::new(&shared.path).with_buf_chunk_size(STREAM_CHUNK_SIZE);
    let Ok(mut resp) = service.oneshot(request).await;

    if resp.status() == StatusCode::NOT_FOUND {
        // 并发竞态下原文件在打开瞬间被删，立即剔除并同步网页端
        let _ = ctx.app.remove_shared_file(&id);
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "源文件已不存在，已自动从共享列表移除"
            })),
        )
            .into_response();
    }

    let disposition = build_content_disposition(&shared.name);
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));

    resp.into_response()
}

fn build_content_disposition(filename: &str) -> String {
    let ascii_fallback: String = filename
        .chars()
        .map(|ch| {
            if ch.is_ascii() && !matches!(ch, '"' | '\\' | '\r' | '\n') && !ch.is_ascii_control() {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let fallback = if ascii_fallback.trim().is_empty() {
        "download".to_owned()
    } else {
        ascii_fallback
    };
    let encoded = utf8_percent_encode(filename, RFC5987_ENCODE_SET);
    format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}
