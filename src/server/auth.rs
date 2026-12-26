//! 访问密码鉴权中间件、HttpOnly Cookie 会话签发与单 IP 防暴力破解限流。

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{Extensions, HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::server::{ClientPeer, ServerContext};

pub const SESSION_COOKIE_NAME: &str = "landrop_session";
const MAX_CONSECUTIVE_FAILURES: u32 = 5;
const LOCKOUT_DURATION: Duration = Duration::from_secs(30);
const MAX_TRACKED_IPS: usize = 512;

/// 内存态单 IP 失败次数防爆破限流器。
#[derive(Debug, Default)]
pub struct AuthRateLimiter {
    records: Mutex<HashMap<IpAddr, AttemptRecord>>,
}

#[derive(Debug, Clone, Copy)]
struct AttemptRecord {
    failures: u32,
    locked_until: Option<Instant>,
    last_seen: Instant,
}

impl AuthRateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// 检查该 IP 当前是否处于冷却封禁期；若是则返回剩余冷却秒数。
    pub fn check_locked(&self, ip: IpAddr) -> Option<u64> {
        let mut guard = self.records.lock().expect("rate limiter poisoned");
        let now = Instant::now();
        let record = guard.get_mut(&ip)?;
        if let Some(until) = record.locked_until {
            if now < until {
                let secs = (until - now).as_secs().max(1);
                return Some(secs);
            }
            // 冷却结束，重置失败计数
            record.locked_until = None;
            record.failures = 0;
        }
        None
    }

    /// 记录一次鉴权失败；达到阈值后触发冷却并返回 `(当前失败次数, 剩余冷却秒数)`。
    pub fn record_failure(&self, ip: IpAddr) -> (u32, Option<u64>) {
        let mut guard = self.records.lock().expect("rate limiter poisoned");
        let now = Instant::now();

        if guard.len() >= MAX_TRACKED_IPS {
            guard.retain(|_, rec| now.duration_since(rec.last_seen) < Duration::from_secs(300));
        }

        let entry = guard.entry(ip).or_insert(AttemptRecord {
            failures: 0,
            locked_until: None,
            last_seen: now,
        });
        entry.last_seen = now;
        entry.failures = entry.failures.saturating_add(1);

        if entry.failures >= MAX_CONSECUTIVE_FAILURES {
            entry.locked_until = Some(now + LOCKOUT_DURATION);
            (entry.failures, Some(LOCKOUT_DURATION.as_secs()))
        } else {
            (entry.failures, None)
        }
    }

    /// 鉴权成功后清空该 IP 失败计数。
    pub fn reset(&self, ip: IpAddr) {
        if let Ok(mut guard) = self.records.lock() {
            guard.remove(&ip);
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub auth_enabled: bool,
    pub authenticated: bool,
    pub max_upload_bytes: Option<u64>,
    pub port: u16,
    pub session_epoch: u64,
}

#[derive(Debug, Deserialize)]
pub struct AuthRequest {
    pub password: String,
}

#[derive(Debug, Serialize)]
struct AuthErrorResponse {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failures: Option<u32>,
}

/// `GET /api/status`：无需鉴权，返回是否开启密码保护、当前会话鉴权状态及单文件上传限制。
pub async fn get_status(State(ctx): State<Arc<ServerContext>>, headers: HeaderMap) -> Response {
    let cfg = ctx.app.config();
    let authenticated = is_request_authenticated(&ctx, &headers);
    Json(StatusResponse {
        auth_enabled: cfg.auth_enabled,
        authenticated,
        max_upload_bytes: cfg.max_upload_bytes,
        port: ctx.app.active_port(),
        session_epoch: ctx.app.session_epoch(),
    })
    .into_response()
}

/// `POST /api/auth`：提交访问密码，验证通过后下发 `HttpOnly` + `SameSite=Strict` 会话 Cookie。
pub async fn post_auth(
    State(ctx): State<Arc<ServerContext>>,
    extensions: Extensions,
    Json(payload): Json<AuthRequest>,
) -> Response {
    let client_ip = extensions
        .get::<ConnectInfo<ClientPeer>>()
        .map(|ConnectInfo(peer)| peer.0.ip())
        .or_else(|| {
            extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(addr)| addr.ip())
        })
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

    let cfg = ctx.app.config();
    if !cfg.auth_enabled {
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    }

    if let Some(retry_after) = ctx.rate_limiter.check_locked(client_ip) {
        let mut resp = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(AuthErrorResponse {
                error: format!("连续输错次数过多，请在 {retry_after} 秒后再试"),
                retry_after: Some(retry_after),
                failures: None,
            }),
        )
            .into_response();
        if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, val);
        }
        return resp;
    }

    if ctx.app.verify_password(payload.password.trim()) {
        ctx.rate_limiter.reset(client_ip);
        let token = ctx.app.current_session_token();
        let cookie = format!("{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/");

        let mut resp = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
        if let Ok(val) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(header::SET_COOKIE, val);
        }
        return resp;
    }

    let (failures, locked_secs) = ctx.rate_limiter.record_failure(client_ip);
    if let Some(retry_after) = locked_secs {
        let mut resp = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(AuthErrorResponse {
                error: format!("连续输错 {failures} 次，请在 {retry_after} 秒后再试"),
                retry_after: Some(retry_after),
                failures: Some(failures),
            }),
        )
            .into_response();
        if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, val);
        }
        return resp;
    }

    (
        StatusCode::UNAUTHORIZED,
        Json(AuthErrorResponse {
            error: "密码不正确，请重新输入".into(),
            retry_after: None,
            failures: Some(failures),
        }),
    )
        .into_response()
}

/// `POST /api/logout`：注销当前浏览器会话 Cookie。
pub async fn post_logout() -> Response {
    let expired = format!("{SESSION_COOKIE_NAME}=; Max-Age=0; HttpOnly; SameSite=Strict; Path=/");
    let mut resp = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&expired) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

/// 保护接口鉴权中间件：当开启密码保护时拦截未持有效会话 Cookie 的请求。
pub async fn require_auth(
    State(ctx): State<Arc<ServerContext>>,
    request: Request,
    next: Next,
) -> Response {
    if is_request_authenticated(&ctx, request.headers()) {
        return next.run(request).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        Json(AuthErrorResponse {
            error: "需要验证访问密码".into(),
            retry_after: None,
            failures: None,
        }),
    )
        .into_response()
}

pub fn is_request_authenticated(ctx: &ServerContext, headers: &HeaderMap) -> bool {
    if !ctx.app.config().auth_enabled {
        return true;
    }
    extract_session_cookie(headers).is_some_and(|token| ctx.app.verify_session_token(token))
}

fn extract_session_cookie(headers: &HeaderMap) -> Option<&str> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let trimmed = pair.trim();
            if let Some((name, val)) = trimmed.split_once('=')
                && name.trim() == SESSION_COOKIE_NAME
            {
                return Some(val.trim());
            }
        }
    }
    None
}
