//! 单实例本地进程锁与环回唤醒服务。
//!
//! - 借助 `std::fs::File::try_lock` 获取操作系统级排他文件锁（进程意外终止时内核自动释放，无僵尸锁问题）；
//! - 主实例监听 `127.0.0.1:0` 并在配套信息文件写入 `<port>:<nonce>`；
//! - 二次启动检测到锁已被占用后，向主实例发送带随机令牌的唤醒指令，主实例收到后立即唤起左键上传浮窗。

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rand::RngCore;

const LOCK_FILE_NAME: &str = "instance.lock";
const WAKEUP_FILE_NAME: &str = "instance.wakeup";

/// 单实例争抢结果。
pub enum AcquireOutcome {
    /// 当前进程获得主实例权，附带生命周期守卫与二次启动唤醒接收端。
    Primary {
        guard: SingleInstanceGuard,
        wake_rx: tokio::sync::mpsc::UnboundedReceiver<()>,
    },
    /// 已有主实例正在运行；`woken` 表示是否已成功通知对方唤起上传浮窗。
    AlreadyRunning { woken: bool },
}

/// 主实例生命周期守卫：Drop 时自动停止唤醒监听线程、清理状态文件并释放系统文件锁。
pub struct SingleInstanceGuard {
    _lock_file: File,
    wakeup_file: PathBuf,
    listen_addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SingleInstanceGuard {
    /// 返回当前唤醒服务绑定的本地环回地址（用于测试与诊断）。
    pub fn listen_addr(&self) -> SocketAddr {
        self.listen_addr
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        // 主动建立一次短连接以立即解除 accept() 阻塞
        let _ = TcpStream::connect_timeout(&self.listen_addr, Duration::from_millis(200));
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        let _ = fs::remove_file(&self.wakeup_file);
    }
}

/// 在默认系统应用配置目录中执行单实例检测与锁获取；若配置目录不可写则回退至系统临时目录。
pub fn acquire_default() -> io::Result<AcquireOutcome> {
    let primary_dir = default_lock_dir()?;
    match acquire_in(&primary_dir) {
        Ok(outcome) => Ok(outcome),
        Err(_) => {
            let fallback_dir = std::env::temp_dir().join("lan-drop");
            acquire_in(&fallback_dir)
        }
    }
}

/// 在指定目录中执行单实例检测与锁获取（便于单元测试完全隔离运行）。
pub fn acquire_in(dir: &Path) -> io::Result<AcquireOutcome> {
    fs::create_dir_all(dir)?;

    let lock_path = dir.join(LOCK_FILE_NAME);
    let wakeup_path = dir.join(WAKEUP_FILE_NAME);

    let lock_file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)?;

    match lock_file.try_lock() {
        Ok(()) => start_primary(lock_file, wakeup_path),
        Err(std::fs::TryLockError::WouldBlock) => {
            let woken = notify_existing_instance(&wakeup_path);
            Ok(AcquireOutcome::AlreadyRunning { woken })
        }
        Err(std::fs::TryLockError::Error(err)) => Err(err),
    }
}

fn default_lock_dir() -> io::Result<PathBuf> {
    if let Some(base) = dirs::config_dir() {
        return Ok(base.join("lan-drop"));
    }
    Ok(std::env::temp_dir().join("lan-drop"))
}

fn generate_nonce() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    let mut hex = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn start_primary(lock_file: File, wakeup_file: PathBuf) -> io::Result<AcquireOutcome> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let listen_addr = listener.local_addr()?;
    let nonce = generate_nonce();

    write_wakeup_info(&wakeup_file, listen_addr.port(), &nonce)?;

    let (wake_tx, wake_rx) = tokio::sync::mpsc::unbounded_channel();
    let shutdown = Arc::new(AtomicBool::new(false));
    let worker_shutdown = Arc::clone(&shutdown);
    let expected_cmd = format!("WAKE {nonce}");

    let worker = thread::Builder::new()
        .name("landrop-wakeup".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                if worker_shutdown.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = incoming else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

                let mut line = String::new();
                let mut reader = BufReader::new(&stream);
                if reader.read_line(&mut line).is_ok() && line.trim() == expected_cmd {
                    let _ = wake_tx.send(());
                    let _ = stream.write_all(b"OK\n");
                    let _ = stream.flush();
                }
            }
        })?;

    Ok(AcquireOutcome::Primary {
        guard: SingleInstanceGuard {
            _lock_file: lock_file,
            wakeup_file,
            listen_addr,
            shutdown,
            worker: Some(worker),
        },
        wake_rx,
    })
}

fn write_wakeup_info(wakeup_file: &Path, port: u16, nonce: &str) -> io::Result<()> {
    let payload = format!("{port}:{nonce}\n");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(wakeup_file)?;
    file.write_all(payload.as_bytes())?;
    file.flush()
}

fn notify_existing_instance(wakeup_file: &Path) -> bool {
    // 兼容并发双开时主实例刚抢到锁、尚未写完 wakeup 文件的短暂窗口
    for attempt in 0..8 {
        if let Some((port, nonce)) = read_wakeup_info(wakeup_file)
            && send_wake_command(port, &nonce)
        {
            return true;
        }
        if attempt < 7 {
            thread::sleep(Duration::from_millis(50));
        }
    }
    false
}

fn read_wakeup_info(wakeup_file: &Path) -> Option<(u16, String)> {
    let content = fs::read_to_string(wakeup_file).ok()?;
    let trimmed = content.trim();
    let (port_str, nonce) = trimmed.split_once(':')?;
    let port: u16 = port_str.parse().ok()?;
    if port == 0 || nonce.is_empty() {
        return None;
    }
    Some((port, nonce.to_owned()))
}

fn send_wake_command(port: u16, nonce: &str) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let cmd = format!("WAKE {nonce}\n");
    if stream.write_all(cmd.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }

    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut resp).is_ok() && resp.trim() == "OK"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let mut suffix = [0u8; 8];
        rand::rng().fill_bytes(&mut suffix);
        let hex: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
        std::env::temp_dir().join(format!("landrop-test-{label}-{hex}"))
    }

    #[tokio::test]
    async fn second_instance_wakes_primary_and_guard_drop_releases_lock() {
        let dir = unique_temp_dir("single-instance");

        let first = acquire_in(&dir).expect("首次获取单实例锁应成功");
        let (guard, mut wake_rx) = match first {
            AcquireOutcome::Primary { guard, wake_rx } => (guard, wake_rx),
            AcquireOutcome::AlreadyRunning { .. } => panic!("首次启动不应被判定为已运行"),
        };

        // 二次启动应检测到已有实例并发送唤醒指令
        let second = acquire_in(&dir).expect("二次启动检测不应报错");
        match second {
            AcquireOutcome::AlreadyRunning { woken } => {
                assert!(woken, "应成功向主实例发送唤醒指令");
            }
            AcquireOutcome::Primary { .. } => panic!("已有主实例时不应重复获得锁"),
        }

        // 主实例应在短时间内收到唤醒事件
        tokio::time::timeout(Duration::from_secs(2), wake_rx.recv())
            .await
            .expect("等待唤醒信号超时")
            .expect("唤醒通道不应提前关闭");

        // 释放主实例守卫后，新实例应可重新正常获取锁
        drop(guard);

        let third = acquire_in(&dir).expect("释放后重新获取单实例锁应成功");
        assert!(matches!(third, AcquireOutcome::Primary { .. }));
        drop(third);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ignores_invalid_nonce_on_wakeup_socket() {
        let dir = unique_temp_dir("invalid-nonce");
        let first = acquire_in(&dir).expect("获取锁应成功");
        let (guard, mut wake_rx) = match first {
            AcquireOutcome::Primary { guard, wake_rx } => (guard, wake_rx),
            AcquireOutcome::AlreadyRunning { .. } => panic!("应为主实例"),
        };

        // 伪造错误令牌连接监听端口，不应触发唤醒
        let mut stream = TcpStream::connect(guard.listen_addr()).expect("应可连接本地唤醒端口");
        stream
            .write_all(b"WAKE wrong-nonce-0000\n")
            .expect("写入伪造指令失败");
        let _ = stream.flush();

        let res = tokio::time::timeout(Duration::from_millis(150), wake_rx.recv()).await;
        assert!(res.is_err(), "伪造令牌不应触发主实例唤醒");

        drop(guard);
        let _ = fs::remove_dir_all(&dir);
    }
}
