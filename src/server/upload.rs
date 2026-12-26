//! 256KB 缓冲流式 Multipart 上传、单文件硬限额校验、`PartFileGuard` 残片回收与原子防覆盖落盘。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tokio::fs::File;
use tokio::io::{AsyncWriteExt, BufWriter};

use crate::server::ServerContext;
use crate::state::{
    PART_FILE_PREFIX, PART_FILE_SUFFIX, ReceivedFileEvent, format_bytes, generate_random_hex,
};

const WRITE_BUFFER_BYTES: usize = 256 * 1024;

/// Windows 系统保留设备文件名，无论是否带扩展名均禁止直接落盘。
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Serialize)]
pub struct UploadedFileReport {
    pub original_name: String,
    pub saved_name: String,
    pub size: u64,
}

#[derive(Debug, Serialize)]
struct UploadResponse {
    uploaded: Vec<UploadedFileReport>,
}

/// RAII 临时 `.part` 文件守卫：只要上传协程因断网、取消或超限提前退出而未调用 `commit`，
/// `Drop` 将立即同步删除磁盘上的临时残片文件。
struct PartFileGuard {
    path: PathBuf,
    committed: bool,
}

impl PartFileGuard {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            committed: false,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for PartFileGuard {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// `POST /api/upload`：流式接收单个或多个文件并安全落盘至主机默认接收目录。
pub async fn upload_files(
    State(ctx): State<Arc<ServerContext>>,
    mut multipart: Multipart,
) -> Response {
    let cfg = ctx.app.config();
    let save_dir = cfg.save_dir;
    let max_bytes = cfg.max_upload_bytes;

    if !save_dir.is_dir() {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "主机接收目录不存在或不可访问",
        );
    }

    let mut uploaded = Vec::new();

    loop {
        let next_field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(err) => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    format!("解析上传数据流失败：{err}"),
                );
            }
        };

        let Some(raw_filename) = next_field.file_name().map(ToOwned::to_owned) else {
            // 忽略非文件普通表单字段
            continue;
        };

        let safe_name = sanitize_filename(&raw_filename);
        let temp_name = format!(
            "{PART_FILE_PREFIX}{}{PART_FILE_SUFFIX}",
            generate_random_hex(12)
        );
        let temp_path = save_dir.join(temp_name);

        let file = match File::create(&temp_path).await {
            Ok(f) => f,
            Err(err) => {
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("无法在接收目录创建临时文件：{err}"),
                );
            }
        };
        let mut guard = PartFileGuard::new(temp_path);
        let mut writer = BufWriter::with_capacity(WRITE_BUFFER_BYTES, file);
        let mut field = next_field;
        let mut written: u64 = 0;

        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    written = written.saturating_add(chunk.len() as u64);
                    if let Some(limit) = max_bytes
                        && written > limit
                    {
                        drop(writer);
                        drop(guard);
                        return error_response(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            format!("文件体积超出主机单文件限制（{}）", format_bytes(limit)),
                        );
                    }
                    if let Err(err) = writer.write_all(&chunk).await {
                        drop(writer);
                        drop(guard);
                        return error_response(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            format!("写入磁盘失败：{err}"),
                        );
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    drop(writer);
                    drop(guard);
                    return error_response(
                        StatusCode::BAD_REQUEST,
                        format!("上传连接中断或数据损坏：{err}"),
                    );
                }
            }
        }

        if let Err(err) = writer.flush().await {
            drop(writer);
            drop(guard);
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("刷新文件缓冲失败：{err}"),
            );
        }
        // 在重命名之前显式关闭文件句柄（Windows 上打开中的文件不可被重命名/硬链接移除）
        let inner_file = writer.into_inner();
        drop(inner_file);

        let final_path = match commit_unique_file(&ctx, &save_dir, guard.path(), &safe_name).await {
            Ok(path) => {
                guard.commit();
                path
            }
            Err(err) => {
                drop(guard);
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("保存上传文件失败：{err}"),
                );
            }
        };

        let saved_name = final_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(safe_name);

        ctx.app.emit_received_file(ReceivedFileEvent {
            saved_name: saved_name.clone(),
            saved_path: final_path,
            save_dir: save_dir.clone(),
            size: written,
        });

        uploaded.push(UploadedFileReport {
            original_name: raw_filename,
            saved_name,
            size: written,
        });
    }

    if uploaded.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "未检测到任何待上传的文件");
    }

    (StatusCode::OK, Json(UploadResponse { uploaded })).into_response()
}

/// 在进程内目录落盘互斥锁保护下，按 `name.ext` -> `name (1).ext` -> `name (2).ext`
/// 原子完成防覆盖落盘；优先尝试 `hard_link` 杜绝跨进程覆盖，不支持硬链接的文件系统自动回退至 `rename`。
async fn commit_unique_file(
    ctx: &ServerContext,
    save_dir: &Path,
    temp_path: &Path,
    safe_name: &str,
) -> std::io::Result<PathBuf> {
    let _lock = ctx.commit_lock.lock().await;
    let (stem, ext) = split_stem_and_ext(safe_name);

    let mut counter: u32 = 0;
    loop {
        let candidate_name = if counter == 0 {
            safe_name.to_owned()
        } else {
            format!("{stem} ({counter}){ext}")
        };
        let candidate_path = save_dir.join(&candidate_name);

        if candidate_path.exists() {
            counter = counter.saturating_add(1);
            continue;
        }

        match fs::hard_link(temp_path, &candidate_path) {
            Ok(()) => {
                let _ = fs::remove_file(temp_path);
                return Ok(candidate_path);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                counter = counter.saturating_add(1);
                continue;
            }
            Err(_) => {
                // exFAT / FAT32 / 部分网络卷不支持硬链接，在互斥锁与非存在检查后执行 rename
                fs::rename(temp_path, &candidate_path)?;
                return Ok(candidate_path);
            }
        }
    }
}

/// 严格清洗上传文件名：防路径穿越、移除控制字符与跨平台非法符号、规避 Windows 保留设备名。
pub fn sanitize_filename(raw: &str) -> String {
    // 先按正反斜杠剥离任何客户端附带的路径前缀
    let base = raw
        .rsplit(['/', '\\'])
        .find(|seg| !seg.is_empty())
        .unwrap_or("");

    let mut cleaned = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    // 去除首尾空白与 Windows 禁止的末尾句点
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).trim();

    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.chars().all(|c| c == '.')
    {
        return "unnamed_file".to_owned();
    }

    // 限制文件名最大字符长度（兼容各平台 255 字节路径限制并保留重命名后缀余量）
    let bounded = truncate_filename_preserving_ext(trimmed, 180);

    // 规避 Windows 保留设备名（如 CON、NUL.txt、COM1.pdf）
    let (stem, ext) = split_stem_and_ext(&bounded);
    let stem_upper = stem.to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem_upper.as_str()) {
        return format!("_{stem}{ext}");
    }

    bounded
}

fn split_stem_and_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(idx) if idx > 0 => (&name[..idx], &name[idx..]),
        _ => (name, ""),
    }
}

fn truncate_filename_preserving_ext(name: &str, max_bytes: usize) -> String {
    if name.len() <= max_bytes {
        return name.to_owned();
    }
    let (stem, ext) = split_stem_and_ext(name);
    let safe_ext = if ext.len() <= 32 { ext } else { "" };
    let budget = max_bytes.saturating_sub(safe_ext.len()).max(1);

    let mut end = 0;
    for (idx, ch) in stem.char_indices() {
        let next = idx + ch.len_utf8();
        if next > budget {
            break;
        }
        end = next;
    }
    let truncated_stem = if end == 0 { "file" } else { &stem[..end] };
    format!("{truncated_stem}{safe_ext}")
}

fn error_response(status: StatusCode, msg: impl Into<String>) -> Response {
    (
        status,
        Json(serde_json::json!({
            "error": msg.into()
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_traversal_illegal_chars_and_windows_reserved_names() {
        assert_eq!(sanitize_filename("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_filename(r"C:\Windows\System32\cmd.exe"), "cmd.exe");
        assert_eq!(
            sanitize_filename("a:b*c?d\"e<f>g|h.txt"),
            "a_b_c_d_e_f_g_h.txt"
        );
        assert_eq!(sanitize_filename("CON"), "_CON");
        assert_eq!(sanitize_filename("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_filename("com1.pdf"), "_com1.pdf");
        assert_eq!(sanitize_filename("..."), "unnamed_file");
        assert_eq!(sanitize_filename("   "), "unnamed_file");
        assert_eq!(sanitize_filename("报告 2026.pdf"), "报告 2026.pdf");
    }
}
