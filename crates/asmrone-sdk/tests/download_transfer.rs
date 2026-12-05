//! Offline regression tests for the transfer layer.
//!
//! They pin two behaviours that were previously broken:
//! * a steady transfer must not be cut off by the per-request deadline, and
//! * a partial `.part` file must resume with `Range`, reporting only the bytes
//!   actually pulled in this run.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use asmrone_sdk::Client;
use asmrone_sdk::ClientConfig;
use asmrone_sdk::domain::common::NodeKind;
use asmrone_sdk::domain::track::TrackNode;
use asmrone_sdk::domain::work::Work;
use asmrone_sdk::download::{self, DownloadOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// How the test server answers a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behavior {
    /// Send the body in slow chunks, keeping every individual read short.
    Steady { chunk: usize, gap: Duration },
    /// Honour `Range: bytes=N-` with a `206` response.
    Range,
    /// Ignore `Range` and replay the whole body with a `200` response.
    IgnoreRange,
}

struct TestServer {
    origin: String,
    url: String,
    /// Every `Range` start the server observed, one entry per request.
    seen: Arc<Mutex<Vec<Option<u64>>>>,
}

async fn spawn(payload: Vec<u8>, behavior: Behavior) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let origin = format!("http://{addr}");

    let payload = Arc::new(payload);
    let seen = Arc::new(Mutex::new(Vec::new()));

    let payload_for_task = Arc::clone(&payload);
    let seen_for_task = Arc::clone(&seen);
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                return;
            };
            let payload = Arc::clone(&payload_for_task);
            let seen = Arc::clone(&seen_for_task);
            tokio::spawn(async move {
                let _ = handle(socket, payload, behavior, seen).await;
            });
        }
    });

    TestServer {
        url: format!("{origin}/payload"),
        origin,
        seen,
    }
}

async fn handle(
    mut socket: TcpStream,
    payload: Arc<Vec<u8>>,
    behavior: Behavior,
    seen: Arc<Mutex<Vec<Option<u64>>>>,
) -> io::Result<()> {
    let mut buf = Vec::new();
    let mut scratch = [0u8; 1024];
    loop {
        let read = socket.read(&mut scratch).await?;
        if read == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&scratch[..read]);
        if buf.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }

    let request = String::from_utf8_lossy(&buf);
    let mut range_start = None;
    for line in request.lines().skip(1) {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range_start = value
                    .trim()
                    .strip_prefix("bytes=")
                    .and_then(|spec| spec.split('-').next())
                    .and_then(|start| start.parse::<u64>().ok());
            }
        }
    }
    seen.lock().expect("range log").push(range_start);

    let total = payload.len() as u64;
    let start = range_start.unwrap_or(0);
    let honors_range = behavior == Behavior::Range && range_start.is_some();

    let (status, content_range, from) = if honors_range {
        if start >= total {
            (
                "416 Range Not Satisfiable",
                Some(format!("bytes */{total}")),
                total,
            )
        } else {
            (
                "206 Partial Content",
                Some(format!("bytes {start}-{}/{total}", total - 1)),
                start,
            )
        }
    } else {
        ("200 OK", None, 0)
    };

    let body = &payload[from as usize..];
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(range) = content_range {
        head.push_str(&format!("Content-Range: {range}\r\n"));
    }
    head.push_str("\r\n");

    socket.write_all(head.as_bytes()).await?;
    socket.flush().await?;

    match behavior {
        Behavior::Steady { chunk, gap } => {
            for piece in body.chunks(chunk.max(1)) {
                socket.write_all(piece).await?;
                socket.flush().await?;
                tokio::time::sleep(gap).await;
            }
        }
        Behavior::Range | Behavior::IgnoreRange => {
            socket.write_all(body).await?;
            socket.flush().await?;
        }
    }

    socket.shutdown().await
}

fn client(origin: &str, timeout: Duration) -> Client {
    let config = ClientConfig::builder()
        .base_url(origin)
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(1))
        .max_retries(3)
        .retry_backoff(Duration::from_millis(10))
        .build()
        .expect("config");
    Client::new(config).expect("client")
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("asmrone-sdk-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn work(id: u32, title: &str) -> Work {
    Work {
        id,
        title: title.to_owned(),
        ..Work::default()
    }
}

fn node(title: &str, url: &str, size: u64) -> TrackNode {
    TrackNode {
        kind: NodeKind::Audio,
        title: title.to_owned(),
        media_download_url: Some(url.to_owned()),
        size: Some(size),
        ..TrackNode::default()
    }
}

fn options(dir: &Path) -> DownloadOptions {
    DownloadOptions {
        output_dir: dir.to_path_buf(),
        cover: false,
        concurrency: 1,
        ..DownloadOptions::default()
    }
}

#[tokio::test]
async fn steady_transfer_outlives_per_request_deadline() {
    let payload = vec![0xA5u8; 64 * 1024];
    let server = spawn(
        payload.clone(),
        Behavior::Steady {
            chunk: 8 * 1024,
            gap: Duration::from_millis(40),
        },
    )
    .await;

    // The transfer spans ~280 ms, far past the 120 ms client deadline, but no
    // single socket read ever stalls that long.
    let client = client(&server.origin, Duration::from_millis(120));
    let dir = temp_dir("steady");
    let work = work(12345, "steady");
    let nodes = [node("track.bin", &server.url, payload.len() as u64)];

    let summary = download::download_tracks(&client, &work, &nodes, &options(&dir), None)
        .await
        .expect("download");

    assert_eq!(summary.downloaded, 1);
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.bytes, payload.len() as u64);

    let path = download::work_directory(&work, &options(&dir)).join("track.bin");
    assert_eq!(std::fs::read(&path).expect("read file"), payload);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn resumes_partial_file_with_range() {
    let payload = (0..5000u32).map(|i| (i % 251) as u8).collect::<Vec<u8>>();
    let server = spawn(payload.clone(), Behavior::Range).await;
    let client = client(&server.origin, Duration::from_secs(5));
    let dir = temp_dir("resume");
    let work = work(54321, "resume");
    let opts = options(&dir);

    let work_dir = download::work_directory(&work, &opts);
    std::fs::create_dir_all(&work_dir).expect("work dir");
    std::fs::write(work_dir.join("track.bin.part"), &payload[..1000]).expect("seed part");

    let nodes = [node("track.bin", &server.url, payload.len() as u64)];
    let summary = download::download_tracks(&client, &work, &nodes, &opts, None)
        .await
        .expect("download");

    assert_eq!(summary.downloaded, 1);
    assert_eq!(
        summary.bytes, 4000,
        "only the remaining bytes should count as transferred"
    );
    assert_eq!(
        std::fs::read(work_dir.join("track.bin")).expect("read file"),
        payload
    );
    assert!(!work_dir.join("track.bin.part").exists());

    let seen = server.seen.lock().expect("range log").clone();
    assert_eq!(seen.len(), 1, "expected a single ranged request");
    assert_eq!(seen[0], Some(1000));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn restarts_when_server_ignores_range() {
    let payload = vec![0x5Au8; 4096];
    let server = spawn(payload.clone(), Behavior::IgnoreRange).await;
    let client = client(&server.origin, Duration::from_secs(5));
    let dir = temp_dir("ignore-range");
    let work = work(777, "ignore-range");
    let opts = options(&dir);

    let work_dir = download::work_directory(&work, &opts);
    std::fs::create_dir_all(&work_dir).expect("work dir");
    std::fs::write(work_dir.join("track.bin.part"), vec![0u8; 1024]).expect("seed part");

    let nodes = [node("track.bin", &server.url, payload.len() as u64)];
    let summary = download::download_tracks(&client, &work, &nodes, &opts, None)
        .await
        .expect("download");

    assert_eq!(summary.downloaded, 1);
    assert_eq!(
        summary.bytes, 4096,
        "the stale prefix must be discarded and re-fetched"
    );
    assert_eq!(
        std::fs::read(work_dir.join("track.bin")).expect("read file"),
        payload
    );

    let seen = server.seen.lock().expect("range log").clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0], Some(1024));

    std::fs::remove_dir_all(&dir).ok();
}
