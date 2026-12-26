//! 编译期内嵌静态资源分发与强 ETag 缓存控制。

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::icon::LOGO_SVG;

const INDEX_HTML: &[u8] = include_bytes!("../../web/index.html");
const STYLES_CSS: &[u8] = include_bytes!("../../web/styles.css");
const APP_JS: &[u8] = include_bytes!("../../web/app.js");

pub async fn serve_index(headers: HeaderMap) -> Response {
    serve_bytes(&headers, INDEX_HTML, "text/html; charset=utf-8", "no-cache")
}

pub async fn serve_css(headers: HeaderMap) -> Response {
    serve_bytes(&headers, STYLES_CSS, "text/css; charset=utf-8", "no-cache")
}

pub async fn serve_js(headers: HeaderMap) -> Response {
    serve_bytes(
        &headers,
        APP_JS,
        "application/javascript; charset=utf-8",
        "no-cache",
    )
}

pub async fn serve_favicon(headers: HeaderMap) -> Response {
    serve_bytes(
        &headers,
        LOGO_SVG.as_bytes(),
        "image/svg+xml; charset=utf-8",
        "public, max-age=86400",
    )
}

fn serve_bytes(
    req_headers: &HeaderMap,
    bytes: &'static [u8],
    content_type: &'static str,
    cache_control: &'static str,
) -> Response {
    let etag = compute_etag(bytes);

    if let Some(inm) = req_headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        && inm.trim() == etag
    {
        let mut resp = StatusCode::NOT_MODIFIED.into_response();
        if let Ok(val) = HeaderValue::from_str(&etag) {
            resp.headers_mut().insert(header::ETAG, val);
        }
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(cache_control),
        );
        return resp;
    }

    let mut resp = (StatusCode::OK, bytes).into_response();
    let headers = resp.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control),
    );
    if let Ok(val) = HeaderValue::from_str(&etag) {
        headers.insert(header::ETAG, val);
    }
    resp
}

/// FNV-1a 64-bit 轻量哈希生成稳定 ETag，零额外哈希库依赖。
fn compute_etag(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("\"{hash:016x}-{}\"", bytes.len())
}
