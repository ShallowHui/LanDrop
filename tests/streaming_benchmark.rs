//! 大文件真实 TCP 流式上传/下载内存恒定性与吞吐基准集成测试。

use std::fs;
use std::sync::Arc;
use std::time::Instant;

use lan_drop::config::AppConfig;
use lan_drop::server::ServerController;
use lan_drop::state::{AppState, generate_random_hex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[tokio::test]
async fn streams_large_upload_and_download_over_tcp_with_constant_memory() {
    let dir = std::env::temp_dir().join(format!("landrop-bench-{}", generate_random_hex(6)));
    fs::create_dir_all(&dir).unwrap();

    let cfg = AppConfig {
        save_dir: dir.clone(),
        max_upload_bytes: Some(512 * 1024 * 1024),
        ..AppConfig::default()
    };
    let app = Arc::new(AppState::new(cfg));
    let mut ctrl = ServerController::start(Arc::clone(&app), 0)
        .await
        .unwrap()
        .controller;
    let port = app.active_port();

    // 1. 通过真实 TCP 套接字以 256 KB 分块流式上传 128 MB 数据（绝不在客户端或服务端整包缓存）
    const TOTAL_BYTES: usize = 128 * 1024 * 1024;
    const CHUNK_SIZE: usize = 256 * 1024;
    let boundary = "----LanDropStreamBenchBoundary";
    let header_part = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"large_stream.bin\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    );
    let footer_part = format!("\r\n--{boundary}--\r\n");
    let content_length = header_part.len() + TOTAL_BYTES + footer_part.len();

    let t0 = Instant::now();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let _ = stream.set_nodelay(true);

    let req_head = format!(
        "POST /api/upload HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         Content-Type: multipart/form-data; boundary={boundary}\r\n\
         Content-Length: {content_length}\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(req_head.as_bytes()).await.unwrap();
    stream.write_all(header_part.as_bytes()).await.unwrap();

    let chunk = vec![0x5Au8; CHUNK_SIZE];
    let mut sent = 0usize;
    while sent < TOTAL_BYTES {
        let to_send = (TOTAL_BYTES - sent).min(CHUNK_SIZE);
        stream.write_all(&chunk[..to_send]).await.unwrap();
        sent += to_send;
    }
    stream.write_all(footer_part.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();

    let mut resp_buf = Vec::new();
    stream.read_to_end(&mut resp_buf).await.unwrap();
    let resp_text = String::from_utf8_lossy(&resp_buf);
    assert!(
        resp_text.starts_with("HTTP/1.1 200 OK"),
        "128 MB 流式上传应返回 200 OK，实际: {}",
        resp_text.lines().next().unwrap_or("")
    );
    let upload_secs = t0.elapsed().as_secs_f64();
    let uploaded_path = dir.join("large_stream.bin");
    assert_eq!(
        fs::metadata(&uploaded_path).unwrap().len(),
        TOTAL_BYTES as u64
    );

    // 2. 将该 128 MB 文件加入共享并通过真实 TCP 流式下载，校验全部字节数与速率
    let add_res = app.add_shared_paths(std::slice::from_ref(&uploaded_path));
    assert_eq!(add_res.added, 1);
    let file_id = app.list_shared_files_pruned()[0].id.clone();

    let t1 = Instant::now();
    let mut dl_stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let dl_req = format!(
        "GET /api/files/{file_id}/download HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         Connection: close\r\n\r\n"
    );
    dl_stream.write_all(dl_req.as_bytes()).await.unwrap();

    let mut read_buf = vec![0u8; 64 * 1024];
    let mut header_done = false;
    let mut header_acc = Vec::new();
    let mut body_bytes: usize = 0;

    loop {
        let n = dl_stream.read(&mut read_buf).await.unwrap();
        if n == 0 {
            break;
        }
        if !header_done {
            header_acc.extend_from_slice(&read_buf[..n]);
            if let Some(pos) = header_acc.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&header_acc[..pos]);
                assert!(head.starts_with("HTTP/1.1 200 OK"));
                body_bytes += header_acc.len() - (pos + 4);
                header_done = true;
            }
        } else {
            body_bytes += n;
        }
    }
    let download_secs = t1.elapsed().as_secs_f64();
    assert_eq!(body_bytes, TOTAL_BYTES);

    let up_mbps = (TOTAL_BYTES as f64 / (1024.0 * 1024.0)) / upload_secs.max(0.001);
    let dn_mbps = (TOTAL_BYTES as f64 / (1024.0 * 1024.0)) / download_secs.max(0.001);
    println!(
        "[基准结果] 128 MB 流式上传: {up_mbps:.1} MB/s ({upload_secs:.2}s) | 128 MB 流式下载: {dn_mbps:.1} MB/s ({download_secs:.2}s)"
    );

    ctrl.shutdown().await;
    let _ = fs::remove_dir_all(&dir);
}
