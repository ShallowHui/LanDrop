//! 运行期全局共享状态：内存共享文件注册表、配置状态、会话令牌、SSE 广播与 `.part` 清理。
//!
//! 严格遵循“收发隔离”与“零磁盘持久化共享列表”原则：
//! - 共享文件仅登记原文件绝对路径（零拷贝），软件退出即自然清空；
//! - 访客上传的文件绝不进入此共享注册表，只写入配置指定的接收目录。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};

use rand::RngCore;
use serde::Serialize;
use subtle::ConstantTimeEq;
use tokio::sync::{broadcast, mpsc};

use crate::config::AppConfig;

pub const PART_FILE_PREFIX: &str = ".landrop-";
pub const PART_FILE_SUFFIX: &str = ".part";

/// 内存共享注册表中的单个对外共享文件元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFile {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub mime: String,
}

/// 面向网页端 JSON API 暴露的共享文件元数据（绝不暴露主机磁盘绝对路径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublicSharedFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub mime: String,
}

impl From<&SharedFile> for PublicSharedFile {
    fn from(file: &SharedFile) -> Self {
        Self {
            id: file.id.clone(),
            name: file.name.clone(),
            size: file.size,
            mime: file.mime.clone(),
        }
    }
}

/// 批量添加共享文件的结果统计，用于左键上传浮窗底部状态提示。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AddFilesResult {
    pub added: usize,
    pub duplicates: usize,
    pub skipped_dirs: usize,
    pub skipped_invalid: usize,
    pub total_shared: usize,
}

/// 服务端推送给所有已连接网页端 SSE 的实时事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseEvent {
    /// 共享文件列表发生增删、清空或失效剔除。
    FilesUpdated,
    /// 上传大小限制等非鉴权配置发生变更。
    ConfigUpdated,
    /// 访问密码开关或密码内容发生变更，要求旧会话立刻重新鉴权。
    AuthChanged,
}

/// 访客成功上传并落盘一个文件后的通知事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedFileEvent {
    pub saved_name: String,
    pub saved_path: PathBuf,
    pub save_dir: PathBuf,
    pub size: u64,
}

/// 配置更新后触发的变更标志位。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfigUpdateOutcome {
    pub port_changed: bool,
    pub auth_changed: bool,
    pub limit_changed: bool,
}

/// 全应用线程安全共享状态机（跨主线程托盘/UI 与后台 Tokio Web 服务共享）。
pub struct AppState {
    config: RwLock<AppConfig>,
    active_port: AtomicU16,
    session_epoch: AtomicU64,
    session_token: RwLock<String>,
    shared_files: RwLock<Vec<SharedFile>>,
    events_tx: broadcast::Sender<SseEvent>,
    received_tx: RwLock<Option<mpsc::UnboundedSender<ReceivedFileEvent>>>,
}

impl AppState {
    /// 使用初始配置构造运行期状态机，并生成首个随机高熵会话令牌。
    pub fn new(config: AppConfig) -> Self {
        let initial_port = config.port;
        let (events_tx, _) = broadcast::channel(64);
        Self {
            config: RwLock::new(config),
            active_port: AtomicU16::new(initial_port),
            session_epoch: AtomicU64::new(1),
            session_token: RwLock::new(generate_random_hex(32)),
            shared_files: RwLock::new(Vec::new()),
            events_tx,
            received_tx: RwLock::new(None),
        }
    }

    /// 绑定接收文件事件通知发送端（供桌面通知模块订阅）。
    pub fn set_received_notifier(&self, tx: mpsc::UnboundedSender<ReceivedFileEvent>) {
        if let Ok(mut guard) = self.received_tx.write() {
            *guard = Some(tx);
        }
    }

    /// 派发访客文件落盘完成事件。
    pub fn emit_received_file(&self, event: ReceivedFileEvent) {
        if let Ok(guard) = self.received_tx.read()
            && let Some(tx) = guard.as_ref()
        {
            let _ = tx.send(event);
        }
    }

    /// 订阅 SSE 状态变更广播。
    pub fn subscribe_events(&self) -> broadcast::Receiver<SseEvent> {
        self.events_tx.subscribe()
    }

    /// 广播 SSE 事件（无监听者时忽略）。
    fn broadcast(&self, event: SseEvent) {
        let _ = self.events_tx.send(event);
    }

    /// 获取当前生效配置快照。
    pub fn config(&self) -> AppConfig {
        self.config.read().expect("config lock poisoned").clone()
    }

    /// 返回当前后台 HTTP 服务实际监听端口。
    pub fn active_port(&self) -> u16 {
        self.active_port.load(Ordering::SeqCst)
    }

    /// 更新实际监听端口（用于启动冲突自动顺延或端口热重启成功后同步）。
    pub fn set_active_port(&self, port: u16) {
        self.active_port.store(port, Ordering::SeqCst);
    }

    /// 返回当前会话代际号（每次修改密码或开关鉴权自增）。
    pub fn session_epoch(&self) -> u64 {
        self.session_epoch.load(Ordering::SeqCst)
    }

    /// 获取当前有效会话 Cookie 令牌。
    pub fn current_session_token(&self) -> String {
        self.session_token
            .read()
            .expect("session_token lock poisoned")
            .clone()
    }

    /// 使用常量时间比对校验访客携带的会话令牌是否有效。
    pub fn verify_session_token(&self, candidate: &str) -> bool {
        let current = self
            .session_token
            .read()
            .expect("session_token lock poisoned");
        constant_time_eq_str(candidate, &current)
    }

    /// 使用常量时间比对校验访客提交的访问密码。
    pub fn verify_password(&self, candidate: &str) -> bool {
        let cfg = self.config.read().expect("config lock poisoned");
        if !cfg.auth_enabled {
            return true;
        }
        constant_time_eq_str(candidate, &cfg.password)
    }

    /// 应用新配置并在需要时轮换会话令牌、广播配置变更。
    pub fn apply_config(&self, new_config: AppConfig) -> ConfigUpdateOutcome {
        let mut cfg_guard = self.config.write().expect("config lock poisoned");
        let port_changed = new_config.port != cfg_guard.port;
        let auth_changed = new_config.auth_changed_since(&cfg_guard);
        let limit_changed = new_config.max_upload_bytes != cfg_guard.max_upload_bytes;
        *cfg_guard = new_config;
        drop(cfg_guard);

        if auth_changed {
            if let Ok(mut tok) = self.session_token.write() {
                *tok = generate_random_hex(32);
            }
            self.session_epoch.fetch_add(1, Ordering::SeqCst);
            self.broadcast(SseEvent::AuthChanged);
        }

        if limit_changed {
            self.broadcast(SseEvent::ConfigUpdated);
        }

        ConfigUpdateOutcome {
            port_changed,
            auth_changed,
            limit_changed,
        }
    }

    /// 零拷贝登记一个或多个本地文件至内存共享列表（自动去重并拦截文件夹）。
    pub fn add_shared_paths(&self, paths: &[PathBuf]) -> AddFilesResult {
        let mut result = AddFilesResult::default();
        let mut files_guard = self
            .shared_files
            .write()
            .expect("shared_files lock poisoned");

        for raw_path in paths {
            let Ok(meta) = fs::metadata(raw_path) else {
                result.skipped_invalid += 1;
                continue;
            };

            if meta.is_dir() {
                result.skipped_dirs += 1;
                continue;
            }
            if !meta.is_file() {
                result.skipped_invalid += 1;
                continue;
            }

            let canonical = fs::canonicalize(raw_path).unwrap_or_else(|_| raw_path.clone());
            let norm_key = normalize_path_key(&canonical);
            let exists = files_guard
                .iter()
                .any(|item| normalize_path_key(&item.path) == norm_key);
            if exists {
                result.duplicates += 1;
                continue;
            }

            let name = raw_path
                .file_name()
                .or_else(|| canonical.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "unnamed_file".to_owned());

            let entry = SharedFile {
                id: generate_random_hex(8),
                mime: guess_mime_type(&name).to_owned(),
                name,
                path: canonical,
                size: meta.len(),
            };
            files_guard.insert(0, entry);
            result.added += 1;
        }

        result.total_shared = files_guard.len();
        drop(files_guard);

        if result.added > 0 {
            self.broadcast(SseEvent::FilesUpdated);
        }
        result
    }

    /// 取消单个文件的对外共享。
    pub fn remove_shared_file(&self, id: &str) -> Option<SharedFile> {
        let mut guard = self
            .shared_files
            .write()
            .expect("shared_files lock poisoned");
        let pos = guard.iter().position(|f| f.id == id)?;
        let removed = guard.remove(pos);
        drop(guard);
        self.broadcast(SseEvent::FilesUpdated);
        Some(removed)
    }

    /// 一键清空全部对外共享文件。
    pub fn clear_shared_files(&self) -> usize {
        let mut guard = self
            .shared_files
            .write()
            .expect("shared_files lock poisoned");
        let count = guard.len();
        guard.clear();
        drop(guard);
        if count > 0 {
            self.broadcast(SseEvent::FilesUpdated);
        }
        count
    }

    /// 获取全部有效共享文件，并自动剔除已被外部删除或移动的失效源文件。
    pub fn list_shared_files_pruned(&self) -> Vec<SharedFile> {
        let mut guard = self
            .shared_files
            .write()
            .expect("shared_files lock poisoned");
        let mut pruned = false;

        guard.retain_mut(|file| match fs::metadata(&file.path) {
            Ok(meta) if meta.is_file() => {
                file.size = meta.len();
                true
            }
            _ => {
                pruned = true;
                false
            }
        });

        let snapshot = guard.clone();
        drop(guard);

        if pruned {
            self.broadcast(SseEvent::FilesUpdated);
        }
        snapshot
    }

    /// 按 ID 获取待下载文件并校验源文件仍存在；若源文件已失效则自动剔除并广播刷新。
    pub fn get_shared_file_checked(&self, id: &str) -> Option<SharedFile> {
        let mut guard = self
            .shared_files
            .write()
            .expect("shared_files lock poisoned");
        let pos = guard.iter().position(|f| f.id == id)?;

        match fs::metadata(&guard[pos].path) {
            Ok(meta) if meta.is_file() => {
                guard[pos].size = meta.len();
                Some(guard[pos].clone())
            }
            _ => {
                guard.remove(pos);
                drop(guard);
                self.broadcast(SseEvent::FilesUpdated);
                None
            }
        }
    }
}

/// 清理接收目录中未完成的 `.landrop-*.part` 临时接收残片文件（启动与退出时调用）。
pub fn cleanup_part_files(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(PART_FILE_PREFIX)
            && name.ends_with(PART_FILE_SUFFIX)
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// 生成密码学安全随机十六进制字符串（长度为 `byte_len * 2`）。
pub fn generate_random_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    rand::rng().fill_bytes(&mut buf);
    let mut out = String::with_capacity(byte_len * 2);
    for b in buf {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// 常量时间字符串比对（避免密码或令牌校验暴露时序侧信道）。
pub fn constant_time_eq_str(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    bool::from(ab.ct_eq(bb))
}

/// 将字节数格式化为易读字符串（B / KB / MB / GB）。
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

fn normalize_path_key(path: &Path) -> String {
    let s = path.to_string_lossy();
    #[cfg(target_os = "windows")]
    {
        s.to_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        s.into_owned()
    }
}

fn guess_mime_type(filename: &str) -> &'static str {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    match ext.as_deref() {
        Some("pdf") => "application/pdf",
        Some("txt" | "log" | "md") => "text/plain; charset=utf-8",
        Some("csv") => "text/csv; charset=utf-8",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("mp4") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("zip") => "application/zip",
        Some("gz") => "application/gzip",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("landrop-state-{tag}-{}", generate_random_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn shared_registry_deduplicates_skips_dirs_and_prunes_deleted_sources() {
        let dir = temp_dir("registry");
        let sub_dir = dir.join("folder_a");
        fs::create_dir_all(&sub_dir).unwrap();
        let file1 = dir.join("report.pdf");
        let file2 = dir.join("clip.mp4");
        fs::write(&file1, b"pdf-content").unwrap();
        fs::write(&file2, b"video-content-1234").unwrap();

        let state = AppState::new(AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        });
        let mut rx = state.subscribe_events();

        // 同时传入 2 个文件、1 个重复路径、1 个文件夹和 1 个不存在路径
        let res = state.add_shared_paths(&[
            file1.clone(),
            file2.clone(),
            file1.clone(),
            sub_dir.clone(),
            dir.join("missing.bin"),
        ]);
        assert_eq!(res.added, 2);
        assert_eq!(res.duplicates, 1);
        assert_eq!(res.skipped_dirs, 1);
        assert_eq!(res.skipped_invalid, 1);
        assert_eq!(res.total_shared, 2);
        assert_eq!(rx.try_recv().unwrap(), SseEvent::FilesUpdated);

        // 外部删除 file1 后查询列表，应自动剔除并推送变更事件
        fs::remove_file(&file1).unwrap();
        let remaining = state.list_shared_files_pruned();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].name, "clip.mp4");
        assert_eq!(rx.try_recv().unwrap(), SseEvent::FilesUpdated);

        // 单独移除与清空
        let removed = state.remove_shared_file(&remaining[0].id);
        assert!(removed.is_some());
        assert_eq!(rx.try_recv().unwrap(), SseEvent::FilesUpdated);
        assert!(state.list_shared_files_pruned().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_config_rotates_session_token_on_auth_change() {
        let dir = temp_dir("auth-rotate");
        let base_cfg = AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        };
        let state = AppState::new(base_cfg.clone());
        let mut rx = state.subscribe_events();

        let initial_token = state.current_session_token();
        assert!(state.verify_session_token(&initial_token));
        assert_eq!(state.session_epoch(), 1);

        // 修改密码保护配置应轮换令牌并广播 AuthChanged
        let mut next_cfg = base_cfg;
        next_cfg.auth_enabled = true;
        next_cfg.password = "secret88".into();
        let outcome = state.apply_config(next_cfg);
        assert!(outcome.auth_changed);
        assert_eq!(state.session_epoch(), 2);
        assert!(!state.verify_session_token(&initial_token));
        assert!(state.verify_password("secret88"));
        assert!(!state.verify_password("wrong"));
        assert_eq!(rx.try_recv().unwrap(), SseEvent::AuthChanged);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_part_files_only_removes_landrop_part_artifacts() {
        let dir = temp_dir("part-cleanup");
        let part1 = dir.join(".landrop-abc123.part");
        let part2 = dir.join(".landrop-def456.part");
        let normal = dir.join("important.part");
        let regular = dir.join("photo.jpg");

        fs::write(&part1, b"partial").unwrap();
        fs::write(&part2, b"partial").unwrap();
        fs::write(&normal, b"keep-me").unwrap();
        fs::write(&regular, b"keep-me").unwrap();

        let removed = cleanup_part_files(&dir);
        assert_eq!(removed, 2);
        assert!(!part1.exists());
        assert!(!part2.exists());
        assert!(normal.exists());
        assert!(regular.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
