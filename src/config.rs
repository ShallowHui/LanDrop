//! 应用配置 TOML 持久化、默认值管理与保存前边界校验。

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rand::RngCore;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 8080;
pub const MIN_PORT: u16 = 1024;
pub const DEFAULT_MAX_UPLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GB

/// 配置校验或读写过程中的错误类型。
#[derive(Debug)]
pub enum ConfigError {
    InvalidSaveDir(String),
    InvalidMaxUploadSize(String),
    InvalidPort(u16),
    EmptyPassword,
    Io(std::io::Error),
    Parse(toml::de::Error),
    Serialize(toml::ser::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSaveDir(msg) => write!(f, "保存目录无效：{msg}"),
            Self::InvalidMaxUploadSize(msg) => write!(f, "上传大小限制无效：{msg}"),
            Self::InvalidPort(port) => {
                write!(
                    f,
                    "端口 {port} 超出有效范围（须在 {MIN_PORT} ~ 65535 之间）"
                )
            }
            Self::EmptyPassword => write!(f, "开启访问密码保护时，密码不能为空"),
            Self::Io(err) => write!(f, "读写配置文件失败：{err}"),
            Self::Parse(err) => write!(f, "解析配置文件失败：{err}"),
            Self::Serialize(err) => write!(f, "序列化配置文件失败：{err}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<toml::de::Error> for ConfigError {
    fn from(value: toml::de::Error) -> Self {
        Self::Parse(value)
    }
}

impl From<toml::ser::Error> for ConfigError {
    fn from(value: toml::ser::Error) -> Self {
        Self::Serialize(value)
    }
}

/// LanDrop 持久化配置（仅包含产品规约中的 5 项核心设置）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 1. 访客上传文件的默认保存目录。
    pub save_dir: PathBuf,
    /// 2. 单文件上传最大字节数；`None` 表示不限制大小。
    pub max_upload_bytes: Option<u64>,
    /// 3. 内置 Web 服务监听端口（1024 ~ 65535）。
    pub port: u16,
    /// 4. 接收文件完成后是否发送系统原生桌面通知。
    pub notify_on_receive: bool,
    /// 5a. 是否启用访问密码 / PIN 码保护。
    pub auth_enabled: bool,
    /// 5b. 访问密码 / PIN 码明文（仅本地用户配置目录持久化）。
    pub password: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            save_dir: default_save_dir(),
            max_upload_bytes: Some(DEFAULT_MAX_UPLOAD_BYTES),
            port: DEFAULT_PORT,
            notify_on_receive: true,
            auth_enabled: false,
            password: String::new(),
        }
    }
}

impl AppConfig {
    /// 返回应用配置文件路径（Windows 优先位于 `<安装目录>\data\config.toml`，macOS 位于 `Application Support`）。
    pub fn default_config_path() -> PathBuf {
        app_data_dir().join("config.toml")
    }

    /// 从默认路径加载配置；若文件不存在或损坏则回退至安全默认值。
    pub fn load_or_default() -> Self {
        let path = Self::default_config_path();
        match Self::load_from(&path) {
            Ok(mut cfg) => {
                // 若持久化的保存目录已被用户删除或不可写，静默回退至默认下载目录避免启动崩溃
                if check_dir_writable(&cfg.save_dir).is_err() {
                    cfg.save_dir = default_save_dir();
                }
                if cfg.port < MIN_PORT {
                    cfg.port = DEFAULT_PORT;
                }
                if cfg.auth_enabled && cfg.password.trim().is_empty() {
                    cfg.auth_enabled = false;
                }
                if matches!(cfg.max_upload_bytes, Some(0)) {
                    cfg.max_upload_bytes = Some(DEFAULT_MAX_UPLOAD_BYTES);
                }
                cfg
            }
            Err(_) => Self::default(),
        }
    }

    /// 从指定 TOML 文件读取配置。
    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path)?;
        let cfg: Self = toml::from_str(&content)?;
        Ok(cfg)
    }

    /// 校验全部 5 项配置合法性（含目标保存目录存在性与实际写入权限探测）。
    pub fn validate(&self) -> Result<(), ConfigError> {
        check_dir_writable(&self.save_dir)?;

        if let Some(limit) = self.max_upload_bytes
            && limit == 0
        {
            return Err(ConfigError::InvalidMaxUploadSize(
                "最大上传大小必须大于 0".into(),
            ));
        }

        if self.port < MIN_PORT {
            return Err(ConfigError::InvalidPort(self.port));
        }

        if self.auth_enabled && self.password.trim().is_empty() {
            return Err(ConfigError::EmptyPassword);
        }

        Ok(())
    }

    /// 校验并持久化到默认配置路径。
    pub fn save(&self) -> Result<(), ConfigError> {
        self.save_to(&Self::default_config_path())
    }

    /// 校验并原子写入指定 TOML 配置文件。
    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp_path)?;
            file.write_all(encoded.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// 判断相比旧配置是否发生密码鉴权策略变更（用于决定是否轮换会话令牌）。
    pub fn auth_changed_since(&self, previous: &Self) -> bool {
        self.auth_enabled != previous.auth_enabled || self.password != previous.password
    }
}

/// 统一解析并缓存应用自身数据目录（存放 `config.toml`、`instance.lock`、`instance.wakeup`）。
///
/// - Windows：优先使用可执行文件同级的 `data` 子目录（随软件安装目录一起管理，卸载时可一键彻底删除）；
///   仅当安装目录只读不可写时回退至 `%APPDATA%\lan-drop` 或系统临时目录。
/// - macOS：因 `.app` 包受代码签名保护不可原地写入，使用标准 `~/Library/Application Support/lan-drop`。
pub fn app_data_dir() -> PathBuf {
    static CACHED: OnceLock<PathBuf> = OnceLock::new();
    CACHED.get_or_init(resolve_app_data_dir).clone()
}

fn resolve_app_data_dir() -> PathBuf {
    let fallback = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("lan-drop");

    #[cfg(target_os = "windows")]
    {
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(exe_dir) = exe_path.parent()
        {
            return resolve_portable_data_dir(exe_dir, &fallback);
        }
        fallback
    }

    #[cfg(not(target_os = "windows"))]
    {
        fallback
    }
}

#[cfg(any(target_os = "windows", test))]
fn resolve_portable_data_dir(exe_dir: &Path, fallback_dir: &Path) -> PathBuf {
    let local_data = exe_dir.join("data");
    if fs::create_dir_all(&local_data).is_ok() && check_dir_writable(&local_data).is_ok() {
        return local_data;
    }
    if fs::create_dir_all(fallback_dir).is_ok() && check_dir_writable(fallback_dir).is_ok() {
        return fallback_dir.to_path_buf();
    }
    std::env::temp_dir().join("lan-drop")
}

/// 获取默认接收目录（优先用户 Downloads，其次用户主目录，最后系统临时目录）。
pub fn default_save_dir() -> PathBuf {
    if let Some(downloads) = dirs::download_dir()
        && downloads.is_dir()
    {
        return downloads;
    }
    if let Some(home) = dirs::home_dir() {
        let candidate = home.join("Downloads");
        if candidate.is_dir() {
            return candidate;
        }
        return home;
    }
    std::env::temp_dir()
}

/// 探测目录是否存在且当前进程具备实际创建/删除文件权限。
pub fn check_dir_writable(dir: &Path) -> Result<(), ConfigError> {
    if !dir.exists() {
        return Err(ConfigError::InvalidSaveDir(format!(
            "目录不存在：{}",
            dir.display()
        )));
    }
    if !dir.is_dir() {
        return Err(ConfigError::InvalidSaveDir(format!(
            "路径不是文件夹：{}",
            dir.display()
        )));
    }

    let mut suffix = [0u8; 6];
    rand::rng().fill_bytes(&mut suffix);
    let hex: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
    let probe = dir.join(format!(".landrop-probe-{hex}.tmp"));

    let create_res = OpenOptions::new().write(true).create_new(true).open(&probe);
    match create_res {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(err) => Err(ConfigError::InvalidSaveDir(format!(
            "目录不可写（{}）：{err}",
            dir.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let mut suffix = [0u8; 8];
        rand::rng().fill_bytes(&mut suffix);
        let hex: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("landrop-cfg-{tag}-{hex}"));
        fs::create_dir_all(&dir).expect("创建测试目录失败");
        dir
    }

    #[test]
    fn roundtrip_toml_save_and_load_with_defaults() {
        let dir = temp_test_dir("roundtrip");
        let save_dir = dir.join("inbox");
        fs::create_dir_all(&save_dir).unwrap();
        let cfg_path = dir.join("config.toml");

        let cfg = AppConfig {
            save_dir: save_dir.clone(),
            max_upload_bytes: Some(512 * 1024 * 1024),
            port: 9090,
            notify_on_receive: false,
            auth_enabled: true,
            password: "pin-2026".into(),
        };
        cfg.save_to(&cfg_path).expect("保存配置应成功");

        let loaded = AppConfig::load_from(&cfg_path).expect("读取配置应成功");
        assert_eq!(loaded, cfg);

        // 缺少部分字段时应由 serde(default) 补全
        let partial_path = dir.join("partial.toml");
        fs::write(&partial_path, "port = 18080\n").unwrap();
        let partial = AppConfig::load_from(&partial_path).expect("局部配置应能反序列化");
        assert_eq!(partial.port, 18080);
        assert_eq!(partial.max_upload_bytes, Some(DEFAULT_MAX_UPLOAD_BYTES));
        assert!(partial.notify_on_receive);
        assert!(!partial.auth_enabled);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validation_rejects_invalid_port_dir_size_and_empty_password() {
        let dir = temp_test_dir("validate");

        let mut cfg = AppConfig {
            save_dir: dir.clone(),
            ..AppConfig::default()
        };
        assert!(cfg.validate().is_ok());

        // 端口过低
        cfg.port = 80;
        assert!(matches!(cfg.validate(), Err(ConfigError::InvalidPort(80))));
        cfg.port = 8080;

        // 大小为 0
        cfg.max_upload_bytes = Some(0);
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::InvalidMaxUploadSize(_))
        ));
        cfg.max_upload_bytes = None; // 不限制大小合法
        assert!(cfg.validate().is_ok());

        // 开启密码但为空
        cfg.auth_enabled = true;
        cfg.password = "   ".into();
        assert!(matches!(cfg.validate(), Err(ConfigError::EmptyPassword)));
        cfg.password = "1234".into();
        assert!(cfg.validate().is_ok());

        // 不存在的目录
        cfg.save_dir = dir.join("does-not-exist");
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::InvalidSaveDir(_))
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_auth_changes_for_session_rotation() {
        let a = AppConfig::default();
        let mut b = a.clone();
        assert!(!b.auth_changed_since(&a));

        b.port = 9999;
        b.notify_on_receive = false;
        assert!(!b.auth_changed_since(&a));

        b.auth_enabled = true;
        b.password = "123456".into();
        assert!(b.auth_changed_since(&a));

        let mut c = b.clone();
        c.password = "654321".into();
        assert!(c.auth_changed_since(&b));
    }

    #[test]
    fn portable_data_dir_prefers_install_subdir_when_writable() {
        let install_dir = temp_test_dir("install");
        let fallback_dir = temp_test_dir("fallback");

        let resolved = resolve_portable_data_dir(&install_dir, &fallback_dir);
        assert_eq!(resolved, install_dir.join("data"));
        assert!(resolved.is_dir());

        let _ = fs::remove_dir_all(&install_dir);
        let _ = fs::remove_dir_all(&fallback_dir);
    }
}
